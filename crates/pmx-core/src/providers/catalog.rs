use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ProviderDescriptor {
    pub name: &'static str,
    pub role: &'static str,
    pub summary: &'static str,
}

#[derive(Debug, Default)]
pub struct ProviderCatalog;

impl ProviderCatalog {
    pub fn list(&self) -> Vec<ProviderDescriptor> {
        vec![
            ProviderDescriptor {
                name: "predexon",
                role: "data",
                summary: "Unified prediction market market-data and cross-platform matching",
            },
            ProviderDescriptor {
                name: "polymarket",
                role: "venue",
                summary: "Primary execution target with official Rust SDK and CLI reference",
            },
            ProviderDescriptor {
                name: "kalshi",
                role: "venue",
                summary: "Regulated exchange with REST and authenticated WebSocket APIs",
            },
            ProviderDescriptor {
                name: "manifold",
                role: "data",
                summary: "Public market discovery source with lighter-weight API coverage",
            },
            ProviderDescriptor {
                name: "bitquery",
                role: "analytics",
                summary: "On-chain lifecycle, trade, and settlement analytics for research",
            },
        ]
    }
}
