#[derive(Debug, Clone)]
pub struct GpuInfo {
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub device_type: String,
    pub backend: String,
    pub driver: String,
    pub driver_info: String,
    pub max_texture_dimension: u32,
}

impl GpuInfo {
    pub fn from_adapter(adapter: &wgpu::Adapter) -> Self {
        let info = adapter.get_info();
        let limits = adapter.limits();

        Self {
            name: info.name,
            vendor_id: info.vendor,
            device_id: info.device,
            device_type: format!("{:?}", info.device_type),
            backend: format!("{:?}", info.backend),
            driver: info.driver,
            driver_info: info.driver_info,
            max_texture_dimension: limits.max_texture_dimension_2d,
        }
    }

    pub fn vendor_name(&self) -> &'static str {
        match self.vendor_id {
            0x10DE => "NVIDIA",
            0x1002 => "AMD",
            0x8086 => "Intel",
            0x106B => "Apple",
            0x1414 => "Microsoft",
            0x5143 => "Qualcomm",
            _ => "Unknown",
        }
    }

    pub fn is_discrete(&self) -> bool {
        self.device_type == "DiscreteGpu"
    }

    pub fn is_integrated(&self) -> bool {
        self.device_type == "IntegratedGpu"
    }
}
