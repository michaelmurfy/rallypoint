# S6 design: adopted window and offscreen render (patch 0142)

- `cmake/dx8_stub/linux_window.cpp`: `Win` gets `adopted` and `ownsDpy`. New C exports: `Linux_AdoptWindow(Display*, Window)` returns an HWND for
  an existing X window (null Display opens our own connection); `Linux_AdoptedWindowResized(hwnd,w,h)`; `Linux_RefreshWindowSize(hwnd)` (XGetGeometry);
  `Linux_IsAdoptedWindow(hwnd)`; `Linux_ReleaseWindow(hwnd)` (frees our state, never destroys the X window). No XSelectInput, WM hints, focus or fullscreen calls.
- Same file: `DestroyWindow`, `SetWindowPos`, `SetWindowText` skip X calls for an adopted window. `linux_cursor.cpp` skips `XDefineCursor` for it.
- `Linux_CreateVulkanSurface` already takes `w->dpy/w->win`, so the adopted window needs no change there.
- `gfx_vulkan.cpp` resize: in `AcquireSwap` (`gfx_vk_post.inl`) an adopted window whose client size differs from `B.extent` gets `DestroySwapchain()` before acquire;
  the existing OUT_OF_DATE/SUBOPTIMAL path stays.
- Offscreen: env `GENERALS_OFFSCREEN=WxH` or `VkGfx_SetOffscreen(w,h)`. `CreateInstanceAndDevice` skips the surface and the present check;
  `CreateSwapchain` makes 3 plain images instead of a swapchain; `AcquireSwap` round-robins them and marks the acquire semaphore used;
  the frame end (around line 1430 of `gfx_vulkan.cpp`) skips present and the renderDone signal.
- Readback: `VkGfx_RequestReadback()` then after the frame `VkGfx_GetReadback(&w,&h)` returns RGBA8 (reuses `RecordShotCopy` and the fence wait of the screenshot path).
- Probe `wb_vk_probe` (`cmake/dx8_stub/wb_vk_probe.cpp`) opens a plain Xlib window, adopts it, then runs the engine's own start-up with `-map`.
