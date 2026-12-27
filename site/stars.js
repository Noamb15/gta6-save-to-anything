// The 200 stars strip: how many stars the project has, straight from GitHub. If they can't be read, the strip keeps
// its text without the bar. From 200 on it says the goal is reached.
(() => {
  const strip = document.getElementById("party"), bar = document.getElementById("stars");
  if (!strip || !bar) return;
  const goal = bar.max, fresh = 5 * 60e3, key = "stars";

  function show(stars) {
    bar.value = Math.min(stars, goal);
    bar.nextElementSibling.textContent = `${stars.toLocaleString("en-US")} of ${goal} stars`;
    bar.parentElement.hidden = false;
    if (stars < goal) return;
    bar.nextElementSibling.textContent = `${stars.toLocaleString("en-US")} stars`;
    strip.querySelector("strong").textContent = "200 stars. Thank you! Save Card is next.";
  }

  let saved = null;
  try { saved = JSON.parse(sessionStorage.getItem(key)); } catch { /* storage is blocked */ }
  if (saved?.stars) show(saved.stars);
  if (saved && Date.now() - saved.at < fresh) return;
  fetch("https://api.github.com/repos/Noamb15/gta6-save-to-anything").then((r) => {
    if (!r.ok) throw new Error(r.status);
    return r.json();
  }).then(({ stargazers_count: stars }) => {
    show(stars);
    try { sessionStorage.setItem(key, JSON.stringify({ stars, at: Date.now() })); } catch { /* storage is blocked */ }
  }).catch(() => {});
})();
