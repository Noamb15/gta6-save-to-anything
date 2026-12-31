// The downloads box at the top and the road to 50,000 above it: every release's downloads, straight from GitHub.
// GitHub gives 100 releases at a time. If it can't be read, both keep their text without the numbers.
(() => {
  const box = document.getElementById("downloads");
  if (!box) return;
  const fresh = 5 * 60e3, key = "downloads";

  function show(total) {
    box.querySelector(".count").textContent = total.toLocaleString("en-US");
    box.querySelector(".numbers").hidden = false;
    const road = document.getElementById("road");
    if (!road) return;
    road.value = Math.min(total, road.max);
    road.nextElementSibling.textContent = `${total.toLocaleString("en-US")} of ${road.max.toLocaleString("en-US")} downloads`;
    road.parentElement.hidden = false;
    if (total < road.max) return;
    road.nextElementSibling.textContent = `${total.toLocaleString("en-US")} downloads`;
    document.querySelector("#party strong").textContent = "50,000 downloads. Thank you! Story Wrapped is next.";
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
