//! The catalog of styles. Each function returns a ready `Kit`; `all()` lists them in catalog order.
//! Sources: UI trend reviews for 2025–2026 (Apple Liquid Glass, glassmorphism, aurora/cosmic gradients,
//! holographic/iridescent, neon cyber, neumorphism, claymorphism, neubrutalism, bento/Swiss minimal,
//! chrome / liquid metal, soft biophilic pastel).

use crate::kit::{Accent, Backdrop, Kit, Mode, Palette, Surface};
use crate::paint::{alpha, hex};
use egui::Color32;

const W: Color32 = Color32::WHITE;
const B: Color32 = Color32::BLACK;

/// All styles in catalog order.
pub fn all() -> Vec<Kit> {
    vec![
        liquid_glass(),
        frosted_glass(),
        cosmic_aurora(),
        holographic(),
        neon_cyber(),
        neumorphism(),
        claymorphism(),
        neubrutalism(),
        bento_minimal(),
        chrome_metal(),
        airy_pastel(),
        sunset_mesh(),
    ]
}

/// Find a style by id.
pub fn by_id(id: &str) -> Option<Kit> {
    all().into_iter().find(|k| k.id == id)
}

/// Apple-style Liquid Glass: clear layers over vivid color, bright rims, pill controls.
pub fn liquid_glass() -> Kit {
    Kit {
        id: "liquid_glass",
        name: "Liquid Glass",
        about: "Shaffof shisha qatlamlar, yorqin qirralar, suzuvchi ranglar",
        source: "Apple Liquid Glass (iOS 26, macOS Tahoe), 2025–2026",
        dark: Palette {
            bg: [hex(0x0B1026), hex(0x1A0F3A), hex(0x07202E), hex(0x120A24)],
            blobs: [alpha(hex(0x3D7BFF), 0.85), alpha(hex(0xC04DFF), 0.75), alpha(hex(0x00D1B2), 0.6)],
            surface: alpha(W, 0.07),
            line: alpha(W, 0.22),
            text: hex(0xF5F7FF),
            text_dim: alpha(hex(0xDDE3FF), 0.62),
            accent: hex(0x5B8CFF),
            accent2: hex(0xB15CFF),
            on_accent: W,
            shade: alpha(B, 0.35),
            light: W,
        },
        light: Palette {
            bg: [hex(0xEAF1FF), hex(0xF6ECFF), hex(0xE6FBF6), hex(0xFFF1F6)],
            blobs: [alpha(hex(0x7FA8FF), 0.8), alpha(hex(0xE29BFF), 0.7), alpha(hex(0x6FF0D6), 0.6)],
            surface: alpha(W, 0.42),
            line: alpha(W, 0.85),
            text: hex(0x0E1430),
            text_dim: alpha(hex(0x0E1430), 0.55),
            accent: hex(0x3F6FFF),
            accent2: hex(0x9B4DFF),
            on_accent: W,
            shade: alpha(hex(0x3A4A8A), 0.18),
            light: W,
        },
        backdrop: Backdrop::Blobs,
        surface: Surface::Glass,
        accent: Accent::Gradient,
        radius: 28.0,
        stroke: 1.0,
        heavy_text: false,
    }
}

/// Classic glassmorphism: frosted, more opaque cards on a gradient.
pub fn frosted_glass() -> Kit {
    Kit {
        id: "frosted_glass",
        name: "Frosted Glass",
        about: "Muzlagan shisha kartalar, yumshoq soya, gradient fon",
        source: "Glassmorphism (Windows Fluent Acrylic, macOS vibrancy)",
        dark: Palette {
            bg: [hex(0x1B2A4A), hex(0x3A1E5C), hex(0x0E3B4A), hex(0x2B1640)],
            blobs: [alpha(hex(0x22D3EE), 0.5), alpha(hex(0xA855F7), 0.5), alpha(hex(0xF472B6), 0.4)],
            surface: alpha(hex(0x1E2440), 0.55),
            line: alpha(W, 0.14),
            text: hex(0xF1F5F9),
            text_dim: alpha(hex(0xCBD5E1), 0.7),
            accent: hex(0x22D3EE),
            accent2: hex(0x818CF8),
            on_accent: hex(0x05202A),
            shade: alpha(B, 0.4),
            light: W,
        },
        light: Palette {
            bg: [hex(0xA5F3FC), hex(0xC4B5FD), hex(0xBAE6FD), hex(0xF5D0FE)],
            blobs: [alpha(hex(0x67E8F9), 0.6), alpha(hex(0xC084FC), 0.5), alpha(hex(0xF9A8D4), 0.5)],
            surface: alpha(W, 0.6),
            line: alpha(W, 0.9),
            text: hex(0x1E1B4B),
            text_dim: alpha(hex(0x1E1B4B), 0.6),
            accent: hex(0x6366F1),
            accent2: hex(0x06B6D4),
            on_accent: W,
            shade: alpha(hex(0x4338CA), 0.15),
            light: W,
        },
        backdrop: Backdrop::Blobs,
        surface: Surface::Frosted,
        accent: Accent::Gradient,
        radius: 18.0,
        stroke: 1.0,
        heavy_text: false,
    }
}

/// Deep space: stars, aurora bands, violet-teal glow.
pub fn cosmic_aurora() -> Kit {
    Kit {
        id: "cosmic_aurora",
        name: "Cosmic Aurora",
        about: "Kosmos: yulduzlar, qutb shafag'i, binafsha-feruza nur",
        source: "Aurora / cosmic gradient UI (Linear, Raycast, Arc landing pages)",
        dark: Palette {
            bg: [hex(0x03040F), hex(0x070720), hex(0x050A1A), hex(0x02030A)],
            blobs: [alpha(hex(0x2EF2B5), 0.35), alpha(hex(0x6D5BFF), 0.45), alpha(hex(0xB44CFF), 0.3)],
            surface: alpha(hex(0x0E1030), 0.6),
            line: alpha(hex(0x8F8CFF), 0.28),
            text: hex(0xEDEBFF),
            text_dim: alpha(hex(0xB9B6E8), 0.7),
            accent: hex(0x7C6BFF),
            accent2: hex(0x2EE6C0),
            on_accent: W,
            shade: alpha(B, 0.5),
            light: hex(0xE8E6FF),
        },
        light: Palette {
            bg: [hex(0xF3F0FF), hex(0xE9F7FF), hex(0xFDF2FF), hex(0xEFFFF8)],
            blobs: [alpha(hex(0x5EEAD4), 0.45), alpha(hex(0x8B7BFF), 0.4), alpha(hex(0xE879F9), 0.35)],
            surface: alpha(W, 0.65),
            line: alpha(hex(0x6D5BFF), 0.18),
            text: hex(0x17133A),
            text_dim: alpha(hex(0x17133A), 0.55),
            accent: hex(0x6D5BFF),
            accent2: hex(0x14B8A6),
            on_accent: W,
            shade: alpha(hex(0x4C3FBF), 0.15),
            light: hex(0x8B7BFF),
        },
        backdrop: Backdrop::Cosmic,
        surface: Surface::Frosted,
        accent: Accent::Gradient,
        radius: 20.0,
        stroke: 1.0,
        heavy_text: false,
    }
}

/// Iridescent foil: shifting rainbow rims and buttons.
pub fn holographic() -> Kit {
    Kit {
        id: "holographic",
        name: "Holographic",
        about: "Gologramma: kamalak kabi tovlanuvchi qirralar va tugmalar",
        source: "Iridescent / holographic foil, Y2K revival 2025–2026",
        dark: Palette {
            bg: [hex(0x0D0D14), hex(0x14101F), hex(0x0A1418), hex(0x120D18)],
            blobs: [alpha(hex(0x9AF5FF), 0.3), alpha(hex(0xFF9AF2), 0.3), alpha(hex(0xFFF39A), 0.2)],
            surface: hex(0x15151F),
            line: alpha(W, 0.2),
            text: hex(0xF7F7FF),
            text_dim: alpha(hex(0xD6D6F0), 0.62),
            accent: hex(0xB9A6FF),
            accent2: hex(0x8DF2FF),
            on_accent: hex(0x15151F),
            shade: alpha(B, 0.5),
            light: W,
        },
        light: Palette {
            bg: [hex(0xF7F7FB), hex(0xFBF5FF), hex(0xF2FBFF), hex(0xFFFBF2)],
            blobs: [alpha(hex(0x9AF5FF), 0.5), alpha(hex(0xFF9AF2), 0.5), alpha(hex(0xFFF39A), 0.5)],
            surface: alpha(W, 0.9),
            line: alpha(B, 0.08),
            text: hex(0x16161F),
            text_dim: alpha(hex(0x16161F), 0.55),
            accent: hex(0x8B7BFF),
            accent2: hex(0x56D6FF),
            on_accent: hex(0x16161F),
            shade: alpha(hex(0x5050A0), 0.15),
            light: W,
        },
        backdrop: Backdrop::Holo,
        surface: Surface::Holo,
        accent: Accent::Holo,
        radius: 22.0,
        stroke: 1.5,
        heavy_text: false,
    }
}

/// Synthwave / cyber: perspective grid, glowing outlines.
pub fn neon_cyber() -> Kit {
    Kit {
        id: "neon_cyber",
        name: "Neon Cyber",
        about: "Neon: qorong'i fon, to'r, porlovchi chiziqlar",
        source: "Cyberpunk / synthwave neon UI",
        dark: Palette {
            bg: [hex(0x05010D), hex(0x0A0118), hex(0x0A0014), hex(0x000000)],
            blobs: [alpha(hex(0xFF2BD6), 0.55), hex(0x00F0FF), alpha(hex(0x7A00FF), 0.4)],
            surface: alpha(hex(0x0B0518), 0.82),
            line: hex(0xFF2BD6),
            text: hex(0xF2F0FF),
            text_dim: alpha(hex(0x9FF8FF), 0.7),
            accent: hex(0x00F0FF),
            accent2: hex(0xFF2BD6),
            on_accent: hex(0x00F0FF),
            shade: alpha(B, 0.6),
            light: hex(0x00F0FF),
        },
        light: Palette {
            bg: [hex(0xF7F5FF), hex(0xFFF2FC), hex(0xF0FEFF), hex(0xFFFFFF)],
            blobs: [alpha(hex(0xFF2BD6), 0.25), hex(0x00B8D9), alpha(hex(0x7A00FF), 0.2)],
            surface: alpha(W, 0.85),
            line: hex(0xE600B8),
            text: hex(0x14002E),
            text_dim: alpha(hex(0x14002E), 0.55),
            accent: hex(0x0096C7),
            accent2: hex(0xE600B8),
            on_accent: hex(0x0096C7),
            shade: alpha(hex(0x7A00FF), 0.12),
            light: hex(0x00B8D9),
        },
        backdrop: Backdrop::Grid,
        surface: Surface::Neon,
        accent: Accent::Neon,
        radius: 6.0,
        stroke: 1.2,
        heavy_text: false,
    }
}

/// Soft UI: controls extruded from the background by light and shadow.
pub fn neumorphism() -> Kit {
    Kit {
        id: "neumorphism",
        name: "Neumorphism",
        about: "Yumshoq bo'rtma: fon bilan bir rang, yorug'lik va soya bilan",
        source: "Neumorphism / Soft UI",
        dark: Palette {
            bg: [hex(0x2A2D34), hex(0x2A2D34), hex(0x2A2D34), hex(0x2A2D34)],
            blobs: [B; 3],
            surface: hex(0x2A2D34),
            line: alpha(W, 0.04),
            text: hex(0xE4E7EE),
            text_dim: alpha(hex(0xB8BDC9), 0.75),
            accent: hex(0x6C8CFF),
            accent2: hex(0x6C8CFF),
            on_accent: W,
            shade: alpha(hex(0x15171B), 0.9),
            light: alpha(hex(0x3B3F48), 0.9),
        },
        light: Palette {
            bg: [hex(0xE3E8F0), hex(0xE3E8F0), hex(0xE3E8F0), hex(0xE3E8F0)],
            blobs: [B; 3],
            surface: hex(0xE3E8F0),
            line: alpha(B, 0.03),
            text: hex(0x2F3A4F),
            text_dim: alpha(hex(0x2F3A4F), 0.55),
            accent: hex(0x4F6BFF),
            accent2: hex(0x4F6BFF),
            on_accent: W,
            shade: alpha(hex(0xA3B1C6), 0.85),
            light: W,
        },
        backdrop: Backdrop::Solid,
        surface: Surface::Neu,
        accent: Accent::Solid,
        radius: 20.0,
        stroke: 0.0,
        heavy_text: false,
    }
}

/// Clay 3D: puffy pastel volumes with colored shadows.
pub fn claymorphism() -> Kit {
    Kit {
        id: "claymorphism",
        name: "Claymorphism",
        about: "Loy kabi yumshoq hajm, pastel ranglar, rangli soya",
        source: "Claymorphism (soft 3D, 2024–2026)",
        dark: Palette {
            bg: [hex(0x221B33), hex(0x2A1B2F), hex(0x1B2230), hex(0x241A2B)],
            blobs: [B; 3],
            surface: hex(0x3A2F55),
            line: alpha(W, 0.0),
            text: hex(0xFFF5FB),
            text_dim: alpha(hex(0xE9DDF5), 0.7),
            accent: hex(0xFF8FB1),
            accent2: hex(0xFFC36B),
            on_accent: hex(0x3A1022),
            shade: alpha(hex(0x0B0614), 0.7),
            light: hex(0x6B5A96),
        },
        light: Palette {
            bg: [hex(0xFFF1E6), hex(0xF3ECFF), hex(0xE9F8FF), hex(0xFFF7E0)],
            blobs: [B; 3],
            surface: hex(0xFFFFFF),
            line: alpha(B, 0.0),
            text: hex(0x3B2D5C),
            text_dim: alpha(hex(0x3B2D5C), 0.6),
            accent: hex(0x8B6CFF),
            accent2: hex(0xFF8FB1),
            on_accent: W,
            shade: alpha(hex(0x8B6CFF), 0.22),
            light: hex(0xFFFFFF),
        },
        backdrop: Backdrop::Gradient,
        surface: Surface::Clay,
        accent: Accent::Solid,
        radius: 30.0,
        stroke: 0.0,
        heavy_text: true,
    }
}

/// Neubrutalism: thick black outlines, hard shadows, loud flat colors.
pub fn neubrutalism() -> Kit {
    Kit {
        id: "neubrutalism",
        name: "Neubrutalism",
        about: "Qalin qora chiziq, qattiq soya, baland tovushli ranglar",
        source: "Neubrutalism (Gumroad, Figma community)",
        dark: Palette {
            bg: [hex(0x1A1A1A), hex(0x1A1A1A), hex(0x1A1A1A), hex(0x1A1A1A)],
            blobs: [B; 3],
            surface: hex(0x2B2B2B),
            line: hex(0xF5F0E6),
            text: hex(0xF5F0E6),
            text_dim: alpha(hex(0xF5F0E6), 0.7),
            accent: hex(0xFFD23F),
            accent2: hex(0xFF5C8A),
            on_accent: hex(0x111111),
            shade: hex(0xF5F0E6),
            light: hex(0xFFFFFF),
        },
        light: Palette {
            bg: [hex(0xFFF4DE), hex(0xFFF4DE), hex(0xFFF4DE), hex(0xFFF4DE)],
            blobs: [B; 3],
            surface: hex(0xFFFFFF),
            line: hex(0x111111),
            text: hex(0x111111),
            text_dim: alpha(hex(0x111111), 0.65),
            accent: hex(0xFF5C8A),
            accent2: hex(0xFFD23F),
            on_accent: hex(0x111111),
            shade: hex(0x111111),
            light: hex(0xFFFFFF),
        },
        backdrop: Backdrop::Solid,
        surface: Surface::Brutal,
        accent: Accent::Solid,
        radius: 8.0,
        stroke: 2.5,
        heavy_text: true,
    }
}

/// Swiss-minimal bento: neutral tiles, hairlines, one accent.
pub fn bento_minimal() -> Kit {
    Kit {
        id: "bento_minimal",
        name: "Bento Minimal",
        about: "Minimalizm: neytral plitalar, ingichka chiziq, bitta urg'u rangi",
        source: "Bento grid + Swiss minimal (Linear, Vercel, Apple keynote)",
        dark: Palette {
            bg: [hex(0x0A0A0B), hex(0x0A0A0B), hex(0x0A0A0B), hex(0x0A0A0B)],
            blobs: [B; 3],
            surface: hex(0x141416),
            line: alpha(W, 0.08),
            text: hex(0xEDEDEF),
            text_dim: hex(0x8A8A93),
            accent: hex(0x5E6AD2),
            accent2: hex(0x5E6AD2),
            on_accent: W,
            shade: alpha(B, 0.4),
            light: W,
        },
        light: Palette {
            bg: [hex(0xFAFAFA), hex(0xFAFAFA), hex(0xFAFAFA), hex(0xFAFAFA)],
            blobs: [B; 3],
            surface: hex(0xFFFFFF),
            line: alpha(B, 0.08),
            text: hex(0x18181B),
            text_dim: hex(0x71717A),
            accent: hex(0x18181B),
            accent2: hex(0x18181B),
            on_accent: W,
            shade: alpha(B, 0.05),
            light: W,
        },
        backdrop: Backdrop::Solid,
        surface: Surface::Flat,
        accent: Accent::Solid,
        radius: 12.0,
        stroke: 1.0,
        heavy_text: false,
    }
}

/// Chrome / liquid metal: brushed silver and graphite.
pub fn chrome_metal() -> Kit {
    Kit {
        id: "chrome_metal",
        name: "Chrome Metal",
        about: "Suyuq metall: kumush va grafit gradientlari",
        source: "Chrome / liquid metal trend 2026",
        dark: Palette {
            bg: [hex(0x1C1E22), hex(0x111214), hex(0x16181B), hex(0x0B0C0D)],
            blobs: [B; 3],
            surface: hex(0x2A2D32),
            line: alpha(W, 0.18),
            text: hex(0xF0F2F5),
            text_dim: alpha(hex(0xC5CAD3), 0.7),
            accent: hex(0xB8C2CF),
            accent2: hex(0xE3E8EE),
            on_accent: hex(0x15171A),
            shade: alpha(B, 0.55),
            light: hex(0x6A7078),
        },
        light: Palette {
            bg: [hex(0xF2F4F7), hex(0xDDE1E7), hex(0xE8EBEF), hex(0xC9CED6)],
            blobs: [B; 3],
            surface: hex(0xE6E9ED),
            line: alpha(W, 0.9),
            text: hex(0x1B1E23),
            text_dim: alpha(hex(0x1B1E23), 0.55),
            accent: hex(0x5B6470),
            accent2: hex(0x8A939F),
            on_accent: W,
            shade: alpha(hex(0x4A5360), 0.25),
            light: W,
        },
        backdrop: Backdrop::Gradient,
        surface: Surface::Chrome,
        accent: Accent::Metal,
        radius: 14.0,
        stroke: 1.0,
        heavy_text: false,
    }
}

/// Airy pastel: lots of air, sage and sand, soft shadows.
pub fn airy_pastel() -> Kit {
    Kit {
        id: "airy_pastel",
        name: "Airy Pastel",
        about: "Havodor: ko'p bo'sh joy, tabiiy pastel ranglar, yengil soya",
        source: "Biophilic / calm UI (Headspace, Notion calm)",
        dark: Palette {
            bg: [hex(0x1B211E), hex(0x1F2320), hex(0x1A1F21), hex(0x1C1E1B)],
            blobs: [alpha(hex(0x8FBF9F), 0.18), alpha(hex(0xE6C9A8), 0.14), alpha(hex(0x9FB8C9), 0.14)],
            surface: hex(0x252B28),
            line: alpha(W, 0.05),
            text: hex(0xEEF2EC),
            text_dim: alpha(hex(0xC9D2C6), 0.65),
            accent: hex(0x9CCFAE),
            accent2: hex(0xE8C9A0),
            on_accent: hex(0x15211A),
            shade: alpha(B, 0.3),
            light: W,
        },
        light: Palette {
            bg: [hex(0xF7F5EF), hex(0xF2F5EE), hex(0xF4F1EA), hex(0xEEF3F1)],
            blobs: [alpha(hex(0xC8E0CF), 0.7), alpha(hex(0xF3DFC6), 0.6), alpha(hex(0xD3E3EC), 0.6)],
            surface: hex(0xFFFFFF),
            line: alpha(hex(0x2F4A3A), 0.06),
            text: hex(0x24332B),
            text_dim: alpha(hex(0x24332B), 0.55),
            accent: hex(0x4E8A68),
            accent2: hex(0xC9A27A),
            on_accent: W,
            shade: alpha(hex(0x4E6A5A), 0.1),
            light: W,
        },
        backdrop: Backdrop::Blobs,
        surface: Surface::Flat,
        accent: Accent::Solid,
        radius: 24.0,
        stroke: 1.0,
        heavy_text: false,
    }
}

/// Warm mesh gradient: sunset colors under clean cards.
pub fn sunset_mesh() -> Kit {
    Kit {
        id: "sunset_mesh",
        name: "Sunset Mesh",
        about: "Iliq mesh-gradient: quyosh botishi ranglari, toza kartalar",
        source: "Mesh gradient UI (Stripe, Framer, 2024–2026)",
        dark: Palette {
            bg: [hex(0x1A0B1E), hex(0x2A0E1A), hex(0x120A22), hex(0x1F0A12)],
            blobs: [alpha(hex(0xFF6A3D), 0.55), alpha(hex(0xFF3D8B), 0.5), alpha(hex(0x7B3DFF), 0.45)],
            surface: alpha(hex(0x1A0F1C), 0.72),
            line: alpha(W, 0.1),
            text: hex(0xFFF3EE),
            text_dim: alpha(hex(0xF5D9CF), 0.65),
            accent: hex(0xFF7A45),
            accent2: hex(0xFF3D8B),
            on_accent: W,
            shade: alpha(B, 0.45),
            light: W,
        },
        light: Palette {
            bg: [hex(0xFFE3D3), hex(0xFFD6E5), hex(0xE9DDFF), hex(0xFFF0D6)],
            blobs: [alpha(hex(0xFF9E6B), 0.6), alpha(hex(0xFF7AB0), 0.5), alpha(hex(0xA98BFF), 0.5)],
            surface: alpha(W, 0.82),
            line: alpha(W, 0.95),
            text: hex(0x2A1420),
            text_dim: alpha(hex(0x2A1420), 0.55),
            accent: hex(0xF0582A),
            accent2: hex(0xE8337A),
            on_accent: W,
            shade: alpha(hex(0xB0405A), 0.14),
            light: W,
        },
        backdrop: Backdrop::Blobs,
        surface: Surface::Frosted,
        accent: Accent::Gradient,
        radius: 20.0,
        stroke: 1.0,
        heavy_text: false,
    }
}

/// Every style with both modes, for tests and screenshots.
pub fn every_variant() -> Vec<(Kit, Mode)> {
    all().into_iter().flat_map(|k| [(k.clone(), Mode::Dark), (k, Mode::Light)]).collect()
}
