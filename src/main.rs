use ratatui_kit::{
    crossterm::event::{Event, KeyCode, KeyEventKind},
    prelude::*,
    ratatui::{
        layout::{Alignment, Constraint, Direction},
        style::{Stylize},
        text::{Line, Span},
    },
};

use reqwest::Response;
use serde::{Deserialize};
use std::sync::LazyLock;
use tokio;

// Reads ~/.config/tui_rosters/leagues.csv, creating it from default content if it doesn't exist.
// Falls back to default content on any I/O error.
fn load_leagues_csv(default_leagues_csv: String) -> String {    
    let Some(home) = std::env::var_os("HOME") else {
        return default_leagues_csv;
    };    
    let path = std::path::Path::new(&home).join(".config/tui_rosters/leagues.csv");
    match std::fs::read_to_string(&path) {
        Ok(contents) => contents,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("File containing league data {} doesn't exist. Creating a default one.", &path.display());
            eprintln!("Edit this file to add or remove leagues.");
            eprintln!("Each line should be a league name and its ESPN API URL separated by a comma.");
            if let Some(dir) = path.parent() {                
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&path, &default_leagues_csv);
            default_leagues_csv
        }
        Err(_) => default_leagues_csv,
    }
}

static LEAGUES: LazyLock<Vec<(&'static str, &'static str)>> = LazyLock::new(|| {
    let default_leagues_csv = include_str!("../leagues.csv").to_string();
    let leagues_csv = load_leagues_csv(default_leagues_csv).leak();
    leagues_csv.lines().filter_map(|line| {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
             return None;
        }
        let (name, url) = trimmed.split_once(',')?;
        Some((name.trim().trim_matches('"'), url.trim().trim_matches('"')))
    }).collect()
});

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct TeamJson {
    display_name: String,
    id: String,
}

#[derive(Deserialize)]
struct LeagueTeamJson {
    team: TeamJson,
}

#[derive(Deserialize)]
struct LeagueJson {
    teams: Vec<LeagueTeamJson>,
}

#[derive(Deserialize)]
struct SportJson {
    leagues: Vec<LeagueJson>,
}

#[derive(Deserialize)]
struct TeamsPayload {
    sports: Vec<SportJson>,
}
#[derive(Debug, Deserialize, Clone)]
struct AthletePosition {
    abbreviation: String,
}

#[derive(Debug, Deserialize)]
struct BirthPlace { // ESPN API returns "birthPlace" sometimes empty
    country: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Citizenship {
    abbreviation: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Athlete {
    display_name: String,
    jersey: Option<String>,
    display_weight: Option<String>,
    display_height: Option<String>,
    birth_place: Option<BirthPlace>,
    citizenship_country: Option<Citizenship>,
    age: Option<u32>,
    position: Option<AthletePosition>,
    id: String,
}

#[derive(Debug, Deserialize)]
struct PositionalAthlete {
    items: Vec<Athlete>,
    position: String,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Athletes {
    Positional(Vec<PositionalAthlete>),
    Flat(Vec<Athlete>),
}

#[derive(Deserialize)]
struct RosterPayload {
    athletes: Athletes,
}

async fn do_fetch<T>(url: &str) -> T where 
    T: for<'de> Deserialize<'de> {
        let client = reqwest::Client::new();
    
        let response: Response = client
            .get(url)
            .header(reqwest::header::USER_AGENT, "curl/8.5.0") // Works
            .send()
            .await
            .unwrap();        
        
        response.json().await.unwrap()        
}

async fn fetch_teams(url: &str) -> Vec<TeamJson> {
    if url.is_empty() {
        return Vec::new();
    }

    let payload: TeamsPayload = do_fetch(url).await;

    payload.sports.iter()
        .flat_map(|sport| sport.leagues.iter())
        .flat_map(|league| league.teams.iter())
        .map(|league_team| league_team.team.clone())
        .collect::<Vec<TeamJson>>()
}

async fn fetch_roster(url: &str) -> RosterPayload {
    if url.is_empty() {
        return RosterPayload { athletes: Athletes::Flat(Vec::new()) };
    }

    do_fetch(url).await
}

// fn render_athlete_row(athlete: &Athlete) -> AnyElement<'static> {
//     let index = athlete.id.parse::<usize>().unwrap_or(0);
// 
//     let nation = athlete.birth_place.as_ref().map(|b| b.country.clone()).flatten()
//         .or(athlete.citizenship_country.as_ref().map(|c| c.abbreviation.clone())).unwrap_or_default();
//         
//     element!(
//         View(flex_direction: Direction::Horizontal, height: Constraint::Length(1), key: index) {
//             View(width: Constraint::Fill(1)) {
//                 Text(
//                     text: Line::from(athlete.display_name.clone()),
//                     alignment: Alignment::Left,
//                 )
//             }
//             View(width: Constraint::Length(4)) {
//                 Text(
//                     text: Line::from(athlete.jersey.clone().unwrap_or("".to_string())),
//                     alignment: Alignment::Left,
//                 )
//             }
//             View(width: Constraint::Length(10)) {
//                 Text(
//                     text: Line::from(athlete.position.as_ref().map(|p| p.abbreviation.clone()).unwrap_or_default()),
//                     alignment: Alignment::Left,
//                 )
//             }
//             View(width: Constraint::Length(5)) {
//                 Text(
//                     text: Line::from(athlete.age.as_ref().map(|age| age.to_string()).unwrap_or_default()),
//                     alignment: Alignment::Left,
//                 )
//             }
//             View(width: Constraint::Length(10)) {
//                 Text(
//                     text: Line::from(athlete.display_height.clone().unwrap_or_default()),
//                     alignment: Alignment::Left,
//                 )
//             }
//             View(width: Constraint::Length(10)) {
//                 Text(
//                     text: Line::from(athlete.display_weight.clone().unwrap_or_default()),
//                     alignment: Alignment::Left,
//                 )
//             }
//             View(width: Constraint::Length(16)) {
//                 Text(
//                     text: Line::from(nation),
//                     alignment: Alignment::Left,
//                 )
//             }
//         }
//     ).into_any()
// }

fn render_athlete_row(athlete: &Athlete) -> AnyElement<'static> {
    let index = athlete.id.parse::<usize>().unwrap_or(0);
    let jersey = athlete.jersey.as_deref().unwrap_or("");
    let pos = athlete.position.as_ref().map(|p| p.abbreviation.as_str()).unwrap_or("");
    let ht  = athlete.display_height.as_deref().unwrap_or("");
    let wt  = athlete.display_weight.as_deref().unwrap_or("");
    let age = athlete.age.map(|a| a.to_string()).unwrap_or_default();

    let nation = athlete.birth_place.as_ref().map(|b| b.country.clone()).flatten()
            .or(athlete.citizenship_country.as_ref().map(|c| c.abbreviation.clone())).unwrap_or_default();

    element!(
        View(key: index, height: Constraint::Length(1)) {
            Text(
                text: Line::from(vec![
                    Span::from(format!("{:<28}", athlete.display_name)).light_blue(),
                    Span::from(format!(" {:>5} {:>5} {:<7} {:<9} {:>3} {:<20}",
                        jersey, pos, ht, wt, age, nation)),
                ]),
                alignment: Alignment::Left,
            )
        }
    ).into_any()
}

#[component]
fn App(mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
    let mut leagues_index = hooks.use_state(|| None::<usize>);
    let mut leagues_modal_open = hooks.use_state(|| false);
    let leagues_modal_layer = hooks.use_input_layer(leagues_modal_open.get(), true);

    let mut teams_index = hooks.use_state(|| None::<usize>);
    let mut teams_modal_open = hooks.use_state(|| false);
    let teams_modal_layer = hooks.use_input_layer(teams_modal_open.get(), true);

    let (league_name, league_url) = leagues_index.get().map(|index| LEAGUES[index]).unwrap_or(("", ""));
    // Snapshot the current value; the closure must own its data ('static).
    let url_value: String = league_url.to_string();  

    let teams_payload = hooks.use_async_state({
        let url_value = url_value.clone();
        async move || Ok::<_, Vec<TeamJson>>(fetch_teams(&url_value).await)
    }, url_value); // deps: re-runs the fetch when the url or date changes
    
    let (team_name, roster_url) = match (teams_index.get(), teams_payload.data.read().as_ref()) {
           (Some(index), Some(teams)) => teams
               .get(index)
               .map(|team| (team.display_name.clone(), format!("{league_url}/{}/roster", team.id)))
               .unwrap_or_default(),
           _ => ("".to_string(), "".to_string()),   
    };

    let team_names: Vec<String> = teams_payload.data.read().as_ref()
        .iter().flat_map(|league_teams| league_teams.iter())
        .map(|team| team.display_name.clone())  
        .collect();
    
    let roster_payload = hooks.use_async_state({
        let roster_url = roster_url.clone();
               async move || Ok::<_, ()>(fetch_roster(&roster_url).await)
    }, roster_url); 
    
    let mut exit = hooks.use_exit();

    hooks.use_event_handler(EventScope::Current, EventPriority::Normal, move |event| {
        let Event::Key(key) = event else {
            return EventResult::Ignored;
        };
        if key.kind != KeyEventKind::Press {
            return EventResult::Ignored;
        }
    
        match key.code {
            KeyCode::Char('l') | KeyCode::Char('L') => {
                leagues_modal_open.set(true);
                EventResult::Consumed
            },  
            KeyCode::Char('t') | KeyCode::Char('T') => {
                teams_modal_open.set(true);
                EventResult::Consumed
            },              
            KeyCode::Char('q') | KeyCode::Char('Q') => {
                exit();
                EventResult::Consumed
            }
            _ => EventResult::Ignored,
        }
    });

    hooks.use_event_handler(EventScope::Layer(leagues_modal_layer), EventPriority::High, move |event| {
        let Event::Key(key) = event else {
            return EventResult::Ignored;
        };
        if key.kind != KeyEventKind::Press {
            return EventResult::Ignored;
        }

        match key.code {
            KeyCode::Esc => {
                leagues_modal_open.set(false);
                EventResult::Consumed
            }
            _ => EventResult::Ignored,
        }
    });

    hooks.use_event_handler(EventScope::Layer(teams_modal_layer), EventPriority::High, move |event| {
        let Event::Key(key) = event else {
            return EventResult::Ignored;
        };
        if key.kind != KeyEventKind::Press {
            return EventResult::Ignored;
        }

        match key.code {
            KeyCode::Esc => {
                teams_modal_open.set(false);
                EventResult::Consumed
            }
            _ => EventResult::Ignored,
        }
    });   

    element!(
        View(
            flex_direction: Direction::Vertical,
            width: Constraint::Percentage(100),
            height: Constraint::Percentage(100)
        ) {
            Border(
                top_title: Line::from(format!("{}-{}",
                    if league_name.is_empty() { "" } else { league_name },
                    if team_name.is_empty() { "" } else { team_name.as_str() }
                )).centered(),
                bottom_title: Line::from(format!("[L]:League {}[Q]:Quit",
                    if leagues_index.get().is_some() { "[T]:Team " } else { "" }
                )).right_aligned().gray(),
            ) {
                View(height: Constraint::Length(1)) {
                    Text(
                        text: Line::from(format!("{:<28} {:>5} {:>5} {:<7} {:<9} {:>3} {:<20}",
                            "Name", "#", "Pos.", "Height", "Weight", "Age", "Birth|Citizenship")).bold().light_green(),
                        alignment: Alignment::Left,
                    )
                }
                ScrollView(
                    flex_direction: Direction::Vertical,
                    width: Constraint::Percentage(100),
                    height: Constraint::Percentage(100)                
                ) {
                    for row in roster_payload.data.read().iter() {
                        match &row.athletes {
                            Athletes::Positional(positional_athletes) => {
                                for positional in positional_athletes {
                                    View(key: positional.position.clone(), flex_direction: Direction::Horizontal, height: Constraint::Length(1)) {
                                        Text(
                                            text: Line::from(format!("\t{}", positional.position)).light_yellow(),
                                            alignment: Alignment::Left
                                        )
                                    }
                                    for athlete in &positional.items {
                                        { render_athlete_row(athlete) }
                                    }
                                }
                            }
                            Athletes::Flat(flat_athletes) => {
                                for athlete in flat_athletes {
                                    { render_athlete_row(athlete) }
                                }
                            }
                        }
                    }                    
                }
            }            
            Modal(
                open: leagues_modal_open.get(),
                layer: Some(leagues_modal_layer),
                width: Constraint::Length(36),
                height: Constraint::Length(LEAGUES.len() as u16 + 2),
            ) {
                Select::<&'static str>(
                    top_title: Some(Line::from("Select League").centered().white()),
                    bottom_title: Some(Line::from("[Esc]:Cancel ").right_aligned().gray()), 
                    items: LEAGUES.iter().map(|(name, _)| *name).collect::<Vec<&'static str>>(),
                    default_index: leagues_index.get().unwrap_or(0),
                    on_select: move |name: &'static str| {
                        leagues_index.set(LEAGUES.iter().position(|(n, _)| *n == name));
                        teams_index.set(None);
                        leagues_modal_open.set(false);
                        teams_modal_open.set(true);
                    }
                )
            }
            Modal(
                open: teams_modal_open.get(),
                layer: Some(teams_modal_layer),
                width: Constraint::Length(36),
                height: Constraint::Length(LEAGUES.len() as u16 + 2),
            ) {
                Select::<String>(
                    top_title: Some(Line::from("Select Team").centered().white()),
                    bottom_title: Some(Line::from("[Esc]:Cancel ").right_aligned().gray()), 
                    items: team_names.clone(),
                    default_index: teams_index.get().unwrap_or(0),
                    on_select: move |name: String| {
                        teams_index.set(team_names.iter().position(|n| *n == name));
                        teams_modal_open.set(false);
                    }
                )
            }
    })
}

#[tokio::main]
async fn main() {
    let _ = LEAGUES.len(); // force the LazyLock to initialize, so we can print any errors before TUI starts

    element!(App)
        .fullscreen()
        .await
        .expect("Failed to run the application")
}

// #[cfg(test)]
// mod tests;