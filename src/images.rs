use anyhow::{Context, Result, bail};
use image::{DynamicImage, ImageFormat, GenericImageView};
use std::path::{Path, PathBuf};

/// Maximum allowed file size (5MB)
const MAX_FILE_SIZE: usize = 5 * 1024 * 1024;

/// Target dimensions for resized images (square)
const TARGET_SIZE: u32 = 256;

/// Image processing utilities
pub struct ImageProcessor;

impl ImageProcessor {
    /// Validates that the data is a valid image and within size limits
    pub fn validate(data: &[u8]) -> Result<ImageFormat> {
        if data.len() > MAX_FILE_SIZE {
            bail!("Image file too large (max 5MB)");
        }

        // Try to detect format
        let format = image::guess_format(data)
            .context("Unable to determine image format")?;

        // Only allow PNG and JPEG
        match format {
            ImageFormat::Png | ImageFormat::Jpeg => Ok(format),
            _ => bail!("Unsupported image format (only PNG and JPEG allowed)"),
        }
    }

    /// Processes an image: validates, resizes to 256x256 (keeping aspect ratio), and saves
    pub fn process_and_save(data: &[u8], output_path: &Path) -> Result<()> {
        // Validate first
        Self::validate(data)?;

        // Load image
        let img = image::load_from_memory(data)
            .context("Failed to decode image")?;

        // Resize maintaining aspect ratio
        let resized = Self::resize_to_fit(img, TARGET_SIZE, TARGET_SIZE);

        // Save as PNG (consistent format)
        resized.save_with_format(output_path, ImageFormat::Png)
            .context("Failed to save processed image")?;

        Ok(())
    }

    /// Resizes image to fit within max_width x max_height, maintaining aspect ratio
    fn resize_to_fit(img: DynamicImage, max_width: u32, max_height: u32) -> DynamicImage {
        let (width, height) = img.dimensions();

        // Calculate scaling factor
        let width_scale = max_width as f32 / width as f32;
        let height_scale = max_height as f32 / height as f32;
        let scale = width_scale.min(height_scale);

        // Only resize if image is larger than target
        if scale < 1.0 {
            let new_width = (width as f32 * scale) as u32;
            let new_height = (height as f32 * scale) as u32;
            img.resize(new_width, new_height, image::imageops::FilterType::Lanczos3)
        } else {
            img
        }
    }

    /// Gets the path for an input's image
    pub fn get_input_image_path(input_id: u8) -> PathBuf {
        PathBuf::from(format!("assets/images/input-{}.png", input_id))
    }

    /// Deletes an input's image if it exists
    pub fn delete_input_image(input_id: u8) -> Result<()> {
        let path = Self::get_input_image_path(input_id);
        if path.exists() {
            std::fs::remove_file(&path)
                .context("Failed to delete image")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resize_to_fit() {
        // Create a test image (512x512)
        let img = DynamicImage::new_rgb8(512, 512);
        let resized = ImageProcessor::resize_to_fit(img, 256, 256);
        assert_eq!(resized.dimensions(), (256, 256));
    }

    #[test]
    fn test_resize_smaller_image() {
        // Image smaller than target should not be upscaled
        let img = DynamicImage::new_rgb8(128, 128);
        let resized = ImageProcessor::resize_to_fit(img, 256, 256);
        assert_eq!(resized.dimensions(), (128, 128));
    }

    #[test]
    fn test_input_image_path() {
        let path = ImageProcessor::get_input_image_path(5);
        assert_eq!(path.to_str().unwrap(), "assets/images/input-5.png");
    }
}
