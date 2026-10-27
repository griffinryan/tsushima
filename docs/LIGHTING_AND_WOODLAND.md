# Sky-driven lighting and woodland

This milestone implements the [lighting research](REAL_TIME_SAMURAI_CINEMA.md#woodland-lighting-dissection-2026-10) in a procedural test environment. It adapts the illumination principles of *Ghost of Tsushima*, not its assets or proprietary renderer.

## Reference-image analysis

All five user-provided images were visually inspected. They are composition and lighting references, not measurements of material parameters. Their original filenames are preserved.

### Forest vista

[Open reference](../assets/examples/i-TojQRl1tv_-QYQvyPsPdOpBwftJNd59ad3ge1Y98AyPSVpFDrWxUaDBstxVZnnTP4DD1HlClJryEZHvXjRaFuRd96ICXxIMqVXv7dY6CTBf7G5mdfkxzZ1bxhorMk7H_0OUqjKW2oDywiIUl87E6oyilX8mLd_DVZldWe_1Tw.jpeg). Foreground leaves and flowers frame multiple forest and coastal layers. Contrast decreases with depth, with stronger haze in low areas. Test terrain-relative haze and readable distant silhouettes; flowers belong to the next content milestone.

### Golden woodland

[Open reference](../assets/examples/l3ZmxXGlHUNGIXb4TLFyQ7wJAinbehpaUlWpfY9liP345sM5X2Fl2es7dOclaIIAOdGD6BUuRTaFPHpD5S840We3d1N55F_ymVrqtyuz4hdb6AQL7yvyP82Z9rXjLLABRnU9nPxOaVNL4BJsONeVFZVi5_AbMa6vA7Qs_eZhYYw.jpeg). Tall trunks cast long, legible ground shadows through fine wind-driven vegetation. The composition depends on clear shadow direction and bright gaps between trees. Test moving camera, cascade crossings, grass normals, and wind with time held.

### Pampas hillside

[Open reference](../assets/examples/Wbeithh0Olfrp1zdqYFQka9QraaUPqzrEX0Q2hc6onjcQqhTSmwaJQGfNAyAbg0usjXCe1TN4KICg30qlIzp7MFOoyGrg6TtEbqWyKLIOADzGPWyiBKZ3cb4Q_Dsz6i4zvyj765f75zXYb9WcGFGJRGCS_qsj8fmrqBOys4H57s.jpeg). White plumes catch grazing sunlight while darker fern-like understory and rock interrupt the slope. Fine silhouettes read against a quieter, hazier forest. Test ground-level scale, warm/cool separation, and eventual grass-species transitions; do not mistake high exposure for plume transmission.

### Red canopy

[Open reference](../assets/examples/cW0R0o29d_UqzE6uglYFYxJ9ljawxqYwjEOKoxrQ6rMHSnYg5T2wvrq3DA_Rr6U8e-uC_-ew7sJ7DskHgQpqBscPFbv_ehc2COJ-dV-lXS2sfKQoqpfm8xBVoU4T3Vv1jsP9DQBnZrCMsO_gVyqO_99z6jSzr6_u5BVfMANGPJ2iy3hMKnOX_fJtkXCHMtQz.jpeg). Backlit red foliage frames a textured trunk and warm rocky path. Leaves vary in orientation and opacity; the canopy is not uniformly emissive. Test front/back leaf response and shaded bark beneath bright foliage.

### Rock-face shadow study

[Open reference](../assets/examples/vGPRvivnFT8bpnO4Mf2CblzQp2Qkh-xPUI7LTQKxMSn8-8R21CpDv8cYBnfba_RItWJTefvZ9h-uBFcbtecp2GtdVy4aU1SIpLoP5-2MbUld4FHh1XdGDi4iqtrg7a3IK1DmxNPEmnaPd9DfXGhrMJQ7LQez897dKaBp3bmPK9c.jpeg). The large rock face provides a broad receiver for trunk and leaf shadows. Haze separates the enclosed woodland while localized shafts reveal canopy gaps. This is the primary woodland acceptance reference for shadow bias and volumetric occlusion.

## Implemented data flow

1. `Lighting` advances the 24-minute clock, evaluates the celestial direction and above-cloud illuminance, and adapts camera exposure. The same state is uploaded for clouds, cloud shadows, surface lighting, and haze. Weather attenuation is applied by clouds and visibility; the old preset illuminance is used as an exposure reference, avoiding double-darkening overcast scenes.
2. Weather compute samples the previous completed Bevy atmospheric sky LUT. Its cloud-lit environment maps feed both open-world materials and the local probe relighting pass.
3. A startup bake stores degree-two sky visibility on a 31×31×3 grid, spaced 8 m horizontally at terrain-relative heights 1.5, 10, and 30 m. Static porous canopy, trunk, rock, and terrain proxies occlude the sky.
4. GPU relighting multiplies reconstructed visibility by sky radiance, projects the product into RGB SH, and convolves it with the diffuse cosine lobe. Materials interpolate probes and blend to the open environment over the outer 16 m. Back-facing leaf transmission uses the opposite normal. Negative irradiance is clamped.
5. Four texel-stabilized shadow cascades cover 320 m, with a 16 m first cascade and 2048-pixel maps. Separate canopy caster meshes preserve the shadow geometry across visual LOD changes. Cloud transmittance multiplies directional front/back lighting. The prior unshadowed geometric transmission lobe is preserved for thin foliage after visual feedback; front-facing light still receives geometric shadows.
6. A 128×64×64 froxel atlas stores shadowed incident light and height-dependent extinction. It uses logarithmic depth from 0.5 to 1200 m. The depth-terminated integration composites into the MSAA color target before transparent rain.

The atlas occupies 4 MiB in RGBA16F. Visibility and irradiance coefficient buffers occupy approximately 135 and 405 KiB respectively. Four 2048² Depth32Float shadow layers require approximately 64 MiB before driver overhead. These are allocation estimates, not measured GPU residency.

## Woodland and controls

The woodland occupies 240 m around X/Z `(300, -250)`, with tall green tree variants, autumn accents, a small clearing, a curving path, and three rock receivers. Tall variants extend trunk/crown structure without enlarging leaves. Impostor height derives from actual mesh bounds, and baked tangent-space normals let distant crowns respond to changing light.

- **4**: woodland bookmark; **1–3** retain existing views.
- **T**: hold/resume time; **[ / ]**: move one hour; **, / .**: change cycle speed.
- **Space**: pause simulation; weather retains **N / P** controls.
- **F3**: cycle normals, sky visibility, cloud transmittance, and cascade diagnostics.
- `--view woodland --time-of-day 16 --time-hold`: fixed golden-hour exploration.
- `--day-length 1440`: default full-cycle duration in seconds.
- Visual captures hold time by default; `--time-cycle` explicitly advances it.

```sh
cargo run --release -- --view woodland --time-of-day 16 --time-hold --weather clear --weather-hold
python3 scripts/capture.py --view woodland --time-of-day 16 --weather clear --duration 3 --capture-fps 10
```

Capture directories include source hashes, the worktree diff, and per-view lighting metadata. The capture fence waits for streaming, cloud/wind GPU validation, and a ready haze pipeline.

## Deliberate approximations and review risks

- This is outdoor procedural transfer, not a multi-bounce bake. Warm ground bounce is bounded and sky-driven; sunlit-wall bounce and interior masks are absent.
- Visibility proxies do not animate with individual leaves. Fine moving occlusion belongs to directional shadows; rebuilding SH each wind frame would introduce instability and excessive cost.
- Haze uses no temporal history, so teleports and time jumps cannot leave reprojection trails. It uses filtered XY cells and explicit depth integration, not Patry's tricubic/temporal filter. Thin shafts can still reveal the grid in motion.
- Planetary atmospheric scattering remains separate from the denser local height haze. Rain is drawn afterward and does not yet sample the incident-light atlas itself.
- The shared sky read has one-frame latency. Earth-tangent sky mapping assumes the current small world and planet orientation. This is not a general planetary renderer.
- One active shadowed celestial source saves memory but excludes simultaneous sun/moon direct lighting. Moon intensity, a small shared twilight sky floor, and night exposure are cinematic defaults; full Purkinje adaptation is deferred.
- Grass width compensation matches the visible and depth prepasses. Only the directional-shadow specialization fades grass casters between 36 and 52 m, before CPU removal. Canopy proxies prioritize stable silhouettes over exact near-leaf correspondence.

## Next content milestone: a ground layer with habitats

Implement vegetation as habitat distributions, not uniform scatter. Begin with distinct clearing, woodland interior, wet hollow, and rocky-path margins. Derive placement from slope, canopy openness, soil/moisture masks, and exclusion distances; preserve deterministic seeds and streaming budgets.

Build a small authored set with meaningful silhouette differences: short understory grass, taller meadow grass, pampas-like plumes, ferns, broadleaf ground plants, low shrubs, and two restrained flower families. Mix clumps and gaps; reserve flowers for focal areas and habitat transitions. Add leaf litter and exposed earth beneath canopy rather than filling every patch with blades. Do not simply recolor the current grass mesh.

Each family needs near/mid/far geometry, wind hierarchy, shading normals, transmission, occlusion, and a stable shadow policy. Use the existing woodland path and vista as repeatable review locations. New content should support the lighting composition: bright plume edges against darker foliage, readable paths, and spatial layers through haze.

Validation results are recorded in [VALIDATION.md](VALIDATION.md).

## Foliage regression correction

Interactive feedback identified stuttering grass shadows and weaker two-sided foliage lighting during development. The initial implementation had excluded blade-width compensation from every prepass, including camera depth. That broke visible/depth coverage agreement used by contact shadows. Coverage now matches again; a dedicated directional-shadow shader definition controls caster fading without shrinking the camera depth geometry.

The initial change also extended grass casting from 48 to 160 m and enabled geometric shadow reception on transmitted leaf/grass light. Both changes were withdrawn: grass casters now fade over 36–52 m, and thin foliage retains its prior transmission behavior while still receiving front-lobe and cloud shadows. The Gaussian shadow filter is explicit. These changes supersede the original plan's blanket transmitted-shadow reception and prepass width policy.

For motion review, add `--camera-travel` to the capture command. It moves at 4 m/s with a shallow horizontal arc and follows terrain height. `--time-cycle` independently exercises the live celestial clock. `--live-lighting-noise` disables the capture-only noise freeze to exercise interactive contact-shadow sampling as well.


## Ethereal lighting follow-up

The default look now uses world-streamed diffuse transfer and custom HDR contrast,
white adaptation, and night response. `--look baseline` preserves this document's
original woodland-only lighting for comparisons. See the [current implementation
notes](REAL_TIME_SAMURAI_CINEMA.md#ethereal-look-and-streamed-transfer).
Woodland `--camera-travel` follows the procedural path around the rock receivers;
other bookmarks retain the shallow arc. Accelerated celestial playback scales
exposure adaptation with clock speed to avoid sunrise overexposure during reviews.
