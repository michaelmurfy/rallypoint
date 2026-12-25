# Draft issue for contraZH (do not post from this file without the user)

Target: https://github.com/triatomic/contraZH/issues (new issue). This text comes from `TERMS.md` section 7. The Rallypoint repository URL was filled in from `git remote get-url origin`: https://github.com/michaelmurfy/rallypoint . Check it before posting. Posting is the user's step (PLAN U2). Their answers settle PLAN Q1 and Q6 and go into `NOTICE`.

---

**Title:** License and attribution for the Qt WorldBuilder (reuse in Rallypoint)

Hi, I maintain Rallypoint (https://github.com/michaelmurfy/rallypoint, a launcher and patched GeneralsGameCode for macOS, Linux and Windows). We would like to reuse the Qt WorldBuilder from contraZH (`GeneralsMD/Code/Tools/WorldBuilder/qt`, the `src/WBQt*Bridge.cpp` files, `Core/Tools/WorldBuilderMcp` and `tools/worldbuilder_mcp`), under GPL-3.0 with EA's additional terms, keeping all notices.

Questions:

1. The files under `qt/` and most `src/WBQt*` files have no copyright header. Can you confirm they are released under the repository's GPL-3.0 + EA terms, and who the copyright holders are (we see Adriane/Deathscythe and triatomic named in the UI)? Would you accept an added header such as `Copyright (C) <year> <names>; GPL-3.0 with EA additional terms`?
2. How would you like to be credited in our README and NOTICE?
3. Where do `res/WB_CommunityLogo.bmp`, the changed `Toolbar*.bmp`, `WorldBuilder*.ico` and `IDI_Hide/IDI_Show.ico` come from, and under what terms are they offered?
4. Are `qwinhost` and `qwinwidget` unmodified copies of Qt Solutions qtwinmigrate (BSD-3-Clause)? Is any other third-party code pasted into `qt/` or `tools/worldbuilder_mcp`?
5. The changelog mentions a one-time EULA. Is any EULA or additional restriction part of the released tree?
6. Are the linked shaders (including `Trees.vso`) your own or copied from `ShadersZH.big`?
7. May we remove the Discord link and community branding in our copy, or would you prefer we keep it?

Thanks. We will keep all headers and `TheSuperHackers @` tags as they are.

---

Notes for the user (not part of the issue):

- The commit we reviewed is `47b7fb8`. Add it to the issue if you want them to know which tree we mean.
- The issue links to the Rallypoint repository. If it is private or not ready, change the link first.
