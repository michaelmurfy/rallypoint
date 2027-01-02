// The page's moving parts. Everything here is an extra: without it the page is complete, with still pictures.
const calm = matchMedia("(prefers-reduced-motion: reduce)");
const $ = (id) => document.getElementById(id);

const animated = () => Boolean(document.startViewTransition) && !calm.matches;

/** Runs `change` as a view transition of the given kind where the browser has them, else straight away. */
function transition(kind, change) {
  if (!animated()) return Promise.resolve(change());
  document.documentElement.dataset.transition = kind;
  return document.startViewTransition(change).finished.finally(() => delete document.documentElement.dataset.transition);
}

// The footage behind the headline: only the chosen game's clip loads and plays, and only while it is on the screen.
const films = { zh: document.querySelector(".film .zh"), ra2: document.querySelector(".film .ra2") };
const game = () => ($("ra2").checked ? "ra2" : "zh");
let wanted = !calm.matches && !navigator.connection?.saveData;
let seen = true;
function roll() {
  for (const [id, film] of Object.entries(films)) {
    if (wanted && seen && id === game()) film.play().catch(() => {});
    else film.pause();
  }
  $("pause").textContent = wanted ? "Pause" : "Play";
  $("pause").setAttribute("aria-label", wanted ? "Pause the footage" : "Play the footage");
}
$("pause").hidden = false;
$("pause").addEventListener("click", () => { wanted = !wanted; roll(); });
calm.addEventListener("change", () => { wanted = !calm.matches; roll(); });
new IntersectionObserver(([e]) => { seen = e.isIntersecting; roll(); }).observe(document.querySelector(".hero"));

// The launcher tour
const CAPTIONS = {
  play: "Press Play for the full game, or set up a skirmish right here.",
  mods: "Drop a mod's file here and it's installed.",
  maps: "Every map has a picture. Search by name, or filter by how many can play.",
  online: "A room name, a password and a server. Friends type the same three.",
  music: "The soundtrack, played from your own game files.",
  settings: "Your name and game files, graphics, and help when something breaks.",
};
const NAMES = { zh: "Zero Hour", ra2: "Red Alert 2" };
const buttons = [...$("pages").children];
let page = "play";
async function tour(next) {
  page = next === "mods" && game() === "ra2" ? "play" : next; // Red Alert 2 has no Mods page
  for (const b of buttons) b.setAttribute("aria-pressed", b.dataset.page === page);
  const src = `img/launcher-${game()}-${page}.webp`;
  const picture = new Image();
  picture.src = src;
  await picture.decode().catch(() => {});
  if (src !== `img/launcher-${game()}-${page}.webp`) return; // another page was picked meanwhile
  $("tour-img").src = src;
  $("tour-img").alt = `Rallypoint's ${buttons.find((b) => b.dataset.page === page).textContent} page for ${NAMES[game()]}`;
  $("tour-caption").textContent = CAPTIONS[page];
}
$("pages").hidden = false;
$("pages").addEventListener("click", (e) => { if (e.target.dataset.page) tour(e.target.dataset.page); });
// Fetch the other pages once the tour is near, so a click answers at once.
new IntersectionObserver(([e], me) => {
  if (!e.isIntersecting) return;
  me.disconnect();
  for (const b of buttons) new Image().src = `img/launcher-zh-${b.dataset.page}.webp`;
}, { rootMargin: "600px" }).observe($("tour"));

// Changing the game: the new colours spread from where the visitor clicked.
let showing = game(); // the browser may have kept the last choice over a reload
if (showing !== "zh") tour(page);
let point = null;
addEventListener("pointerdown", (e) => { point = [e.clientX, e.clientY]; });
addEventListener("keydown", () => { point = null; });
function choose(id, from) {
  if (id === showing) return;
  showing = id;
  const box = from.getBoundingClientRect();
  const [x, y] = point ?? [box.x + box.width / 2, box.y + box.height / 2];
  const root = document.documentElement.style;
  root.setProperty("--x", `${x}px`);
  root.setProperty("--y", `${y}px`);
  root.setProperty("--r", `${Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y))}px`);
  transition("game", async () => {
    $(id).checked = true;
    roll();
    await tour(page);
  });
}
for (const input of document.querySelectorAll("[name=game]")) {
  input.addEventListener("click", (e) => {
    if (input.id === showing) return;
    e.preventDefault(); // the change happens inside the transition, once the browser has put the old choice back
    setTimeout(() => choose(input.id, input.parentElement));
  });
}
for (const pick of document.querySelectorAll("[data-game]")) {
  pick.hidden = false;
  pick.addEventListener("click", () => choose(pick.dataset.game, pick));
}

// Effects off and on: the slider cuts the top picture. It sweeps across once when it comes into view.
// The picture takes the drag itself: on an iPhone a range input only moves from its handle. The input is for the keyboard.
const compare = $("compare");
const range = compare.querySelector("input");
const cut = () => {
  compare.classList.remove("seen");
  compare.style.setProperty("--at", `${range.value}%`);
};
const drag = (e) => {
  if (e.type === "pointermove" && !e.buttons) return;
  const box = compare.getBoundingClientRect();
  range.value = (e.clientX - box.left) / box.width * 100;
  cut();
};
range.addEventListener("input", cut);
compare.addEventListener("pointerdown", (e) => compare.setPointerCapture(e.pointerId));
compare.addEventListener("pointermove", drag);
compare.addEventListener("click", drag);
new IntersectionObserver(([e], me) => {
  if (!e.isIntersecting) return;
  me.disconnect();
  compare.classList.add("seen");
}, { threshold: .6 }).observe(compare);

// Screenshots open in place instead of leaving the page.
const zoom = $("zoom");
let thumb = null;
for (const link of document.querySelectorAll("a.zoom")) {
  link.addEventListener("click", (e) => {
    if (e.ctrlKey || e.metaKey || e.shiftKey) return;
    e.preventDefault();
    thumb = link.querySelector("img");
    const big = zoom.querySelector("img");
    big.src = link.href;
    big.alt = thumb.alt;
    thumb.style.viewTransitionName = "shot";
    transition("zoom", () => {
      thumb.style.viewTransitionName = "";
      big.style.viewTransitionName = "shot";
      zoom.showModal();
    });
  });
}
function shut() {
  const big = zoom.querySelector("img");
  transition("zoom", () => {
    big.style.viewTransitionName = "";
    thumb.style.viewTransitionName = "shot";
    zoom.close();
  }).then(() => { thumb.style.viewTransitionName = ""; });
}
zoom.addEventListener("click", shut);
zoom.addEventListener("cancel", (e) => { e.preventDefault(); shut(); });

// Commands get a Copy button.
for (const pre of document.querySelectorAll("pre")) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "copy";
  button.textContent = "Copy";
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(pre.querySelector("code").textContent);
      button.textContent = "Copied";
    } catch {
      button.textContent = "Press Ctrl+C";
      getSelection().selectAllChildren(pre.querySelector("code"));
    }
    setTimeout(() => { button.textContent = "Copy"; }, 1600);
  });
  pre.append(button);
}

// The header gets a background and its own Download button once the big one has scrolled away.
new IntersectionObserver(([e]) => $("top").classList.toggle("past", !e.isIntersecting && e.boundingClientRect.top < 0))
  .observe($("download"));
