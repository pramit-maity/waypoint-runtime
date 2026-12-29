use waypoint_runtime::{Resource, Runtime};
fn main() -> Result<(), String> {
    let mut page = Runtime::new(
        "https://shop.example/products",
        "<main><button>Load</button><output></output></main>",
    )?;
    page.register_resource(
        "/data",
        Resource::new("application/json", r#"{"answer":42}"#),
    )?;
    let r = page.eval(
        r#"
 document.querySelector('button').addEventListener('click', async () => {
     const response = await fetch('/data')
     const obj = await response.json()
     document.querySelector('output').textContent = obj.answer
 })
 "#,
    );
    if !r.passed() {
        return Err(r.errors.join("\n"));
    }
    let r = page.click("button");
    if !r.passed() {
        return Err(r.errors.join("\n"));
    }
    let tasks = page.advance(100, 10);
    if !tasks.passed() {
        return Err(tasks.errors.join("\n"));
    }
    let html = page.html();
    if !html.contains("<output>42</output>") {
        return Err(html);
    }
    println!("{html}");
    Ok(())
}
