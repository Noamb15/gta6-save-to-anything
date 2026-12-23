// The downloads box at the top: every release's downloads, straight from GitHub, and how many are left to 25,000.
// GitHub gives 100 releases at a time. If it can't be read, the box keeps its line without the numbers.
(() => {
  const box = document.getElementById("downloads");
  if (!box) return;
  const goal = 25000, fresh = 5 * 60e3, key = "downloads";
  const format = (n) => n.toLocaleString("en-US");

  function show(total) {
    box.querySelector(".count").textContent = format(total);
    box.querySelector(".fill").style.width = `${Math.min(100, (total * 100) / goal)}%`;
    box.querySelector(".left").textContent = total < goal ? `${format(goal - total)} left to ${format(goal)}` : `${format(goal)} reached. Thank you!`;
    if (total >= goal) box.querySelector(".tease").textContent = "Something big is on its way.";
    box.querySelector(".numbers").hidden = false;
  }

  async function read() {
    let total = 0;
    for (let page = 1; ; page++) {
      const r = await fetch(`https://api.github.com/repos/Noamb15/gta6-save-to-anything/releases?per_page=100&page=${page}`);
      if (!r.ok) throw new Error(r.status);
      const releases = await r.json();
      for (const release of releases) for (const file of release.assets) total += file.download_count;
      if (releases.length < 100) return total;
    }
  }

  let saved = null;
  try { saved = JSON.parse(sessionStorage.getItem(key)); } catch { /* storage is blocked */ }
  if (saved?.total) show(saved.total);
  if (saved && Date.now() - saved.at < fresh) return;
  read().then((total) => {
    show(total);
    try { sessionStorage.setItem(key, JSON.stringify({ total, at: Date.now() })); } catch { /* storage is blocked */ }
  }, () => {});
})();
