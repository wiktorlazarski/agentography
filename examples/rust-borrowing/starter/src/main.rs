fn count_visits(stops: Vec<String>, target: String) -> usize {
    stops.iter().filter(|stop| **stop == target).count()
}

fn main() {
    let stops = Vec::from(["Harbor", "Harbor East", "harbor", "Harbor"].map(String::from));
    let target = String::from("Harbor");
    let visits = count_visits(stops.clone(), target.clone());
    println!("{target}: {visits} of {} stops", stops.len());
}
