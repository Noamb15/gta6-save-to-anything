// The poll "What should I add next?": one press sends one vote to this site's own visit counter, as a named event.
// Only the choice is sent. To close the poll, delete this file, the section in index.html and its styles.
(() => {
  const form = document.getElementById("vote");
  if (!form) return;
  const local = ["localhost", "127.0.0.1"].includes(location.hostname); // tests get a name of their own
  const send = form.querySelector("button"), note = document.getElementById("votenote");
  const say = (text, good) => { note.textContent = text; note.className = good ? "yes" : "no"; note.hidden = false; };
  const done = () => { form.querySelectorAll("input, button").forEach((x) => (x.disabled = true)); say("Your vote is in. Thank you!", true); };
  let voted = null;
  try { voted = localStorage.getItem("vote25k"); } catch { /* storage is blocked */ }
  const old = voted && form.querySelector(`input[value="${CSS.escape(voted)}"]`);
  if (old) { old.checked = true; return done(); }
  form.addEventListener("change", () => (send.disabled = false));
  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    const pick = form.querySelector("input:checked");
    if (!pick || send.disabled) return;
    send.disabled = true;
    const q = new URLSearchParams({ p: `vote${local ? "-test" : ""}-site-${pick.value}`, t: pick.dataset.title, e: "true" });
    try {
      const r = await fetch(`https://gta6save.goatcounter.com/count?${q}`, { cache: "no-store", credentials: "omit" });
      if (!r.ok) throw new Error(r.status);
    } catch {
      send.disabled = false;
      return say("Not sent. You may be offline, or an ad blocker stops it. Try again.", false);
    }
    try { localStorage.setItem("vote25k", pick.value); } catch { /* storage is blocked */ }
    done();
  });
})();
