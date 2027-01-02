// Points the download button at the newest release for the visitor's system. Without this script, or when GitHub does
// not answer, the button opens the releases page.
export const FILES = [
  { id: "mac", name: "Mac", file: /_aarch64\.dmg$/, needs: "Needs Apple Silicon (M1 or newer)." },
  { id: "windows", name: "Windows", file: /_x64-setup\.exe$/, needs: "" },
  { id: "deb", name: "Linux (.deb)", file: /_amd64\.deb$/, needs: "For Debian and Ubuntu." },
  { id: "rpm", name: "Linux (.rpm)", file: /\.x86_64\.rpm$/, needs: "For Fedora." },
  { id: "tar", name: "Linux (.tar.gz)", file: /^rallypoint-\d.*-linux-x86_64\.tar\.gz$/, needs: "" },
];

/** The id in FILES for this browser, or null where Rallypoint does not run. */
export function detect(ua, touchPoints = 0) {
  if (/android|iphone|ipad|ipod|cros|aarch64|armv/i.test(ua)) return null;
  if (/windows/i.test(ua)) return "windows";
  if (/macintosh/i.test(ua)) return touchPoints > 1 ? null : "mac"; // an iPad says it is a Mac
  if (/fedora|red hat|suse/i.test(ua)) return "rpm";
  return /linux/i.test(ua) ? "deb" : null;
}

function show() {
  const mine = FILES.find((f) => f.id === detect(navigator.userAgent, navigator.maxTouchPoints));
  const button = document.getElementById("download");
  const label = button.querySelector("span");
  const top = document.getElementById("download-top"); // the small one in the header
  const note = document.getElementById("download-note");
  if (mine) {
    label.textContent = `Download for ${mine.name}`;
    note.textContent = mine.needs;
    document.getElementById(`os-${["mac", "windows"].includes(mine.id) ? mine.id : "linux"}`).open = true;
  } else {
    label.textContent = "See all downloads";
    note.textContent = "Rallypoint runs on a Mac, a Windows PC or Linux. Open this page there to install it.";
  }

  fetch("https://api.github.com/repos/michaelmurfy/rallypoint/releases/latest")
    .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
    .then((release) => {
      const links = [];
      for (const f of FILES) {
        const asset = release.assets.find((a) => f.file.test(a.name));
        if (!asset) continue;
        if (f === mine) {
          button.href = top.href = asset.browser_download_url;
          for (const b of [button, top]) b.addEventListener("click", () => started(note));
          note.textContent = `Version ${release.tag_name.replace(/^v/, "")}, ${Math.round(asset.size / 1e6)} MB. ${f.needs}`;
        } else {
          const a = document.createElement("a");
          a.href = asset.browser_download_url;
          a.textContent = f.name;
          links.push(a);
        }
      }
      if (links.length) document.getElementById("others").replaceChildren(mine ? "Also for" : "Download for", ...links);
    })
    .catch(() => {}); // the links already on the page go to the releases page
}

/** The browser shows little when a download starts, so say what comes next. */
function started(note) {
  const a = document.createElement("a");
  a.href = "#install";
  a.textContent = "Here's how to install it";
  note.replaceChildren("Your download has started. ", a);
}

if (typeof document !== "undefined") show();
