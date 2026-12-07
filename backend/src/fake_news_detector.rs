use crate::models::post_model::Post;
use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;
use std::error::Error;
use tokenizers::Tokenizer;

pub struct FakeNewsDetector {
    session: Session,
    tokenizer: Tokenizer,
}

impl FakeNewsDetector {
    pub fn new(
        model_path: &str,
        tokenizer_path: &str,
    ) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let environment = ort::init().with_name("fake_news_detector").build()?;

        // The session holds its own handle to the environment, keeping it alive
        let session = Session::builder(&environment)?
            .with_optimization_level(GraphOptimizationLevel::Level1)
            .map_err(ort::Error::<()>::from)?
            .commit_from_file(model_path)?;

        // Load the tokenizer
        let tokenizer = Tokenizer::from_file(tokenizer_path)?;

        Ok(FakeNewsDetector { session, tokenizer })
    }

    pub fn validate_post(
        &mut self,
        post: &Post,
    ) -> Result<(String, f32, f32), Box<dyn Error + Send + Sync>> {
        let encoding = self.tokenizer.encode(post.post_content.as_str(), true)?;

        // Convert input IDs and attention mask to vectors
        let input_ids: Vec<i64> = encoding.get_ids().iter().map(|&id| id as i64).collect();
        let attention_mask: Vec<i64> = encoding
            .get_attention_mask()
            .iter()
            .map(|&mask| mask as i64)
            .collect();

        // Ensure the input length is 128 (pad if necessary)
        let mut input_ids_padded = input_ids.clone();
        input_ids_padded.resize(128, 0);
        let mut attention_mask_padded = attention_mask.clone();
        attention_mask_padded.resize(128, 0);

        // Run the model on [1, 128] tensors
        let input_ids_tensor = Tensor::from_array(([1usize, 128], input_ids_padded))?;
        let attention_mask_tensor = Tensor::from_array(([1usize, 128], attention_mask_padded))?;
        let outputs = self
            .session
            .run(ort::inputs![input_ids_tensor, attention_mask_tensor])?;

        // Process the outputs
        let (_, output_array) = outputs[0].try_extract_tensor::<f32>()?;
        println!("Logits: {:?}", output_array);

        // Convert logits to probabilities
        let probabilities = softmax(output_array);
        println!("Probabilities: {:?}", probabilities);

        Ok(classify(&probabilities))
    }
}

/// Returns (label, fake_prob, real_prob). Label order from BERT_Training: index 0 = real ("True"), index 1 = fake.
fn classify(probabilities: &[f32]) -> (String, f32, f32) {
    let (real_prob, fake_prob) = (probabilities[0], probabilities[1]);
    let label = if real_prob > fake_prob { "Real News" } else { "Fake News" };
    (label.to_string(), fake_prob, real_prob)
}

// Softmax function to convert logits to probabilities
fn softmax(logits: &[f32]) -> Vec<f32> {
    let max_logit = logits.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let exps: Vec<f32> = logits.iter().map(|&x| (x - max_logit).exp()).collect();
    let sum_exps: f32 = exps.iter().sum();
    exps.iter().map(|&x| x / sum_exps).collect()
}

#[cfg(test)]
mod tests {
    use super::classify;

    #[test]
    fn classify_reports_probabilities_by_label_index() {
        assert_eq!(classify(&[0.8, 0.2]), ("Real News".to_string(), 0.2, 0.8));
        assert_eq!(classify(&[0.3, 0.7]), ("Fake News".to_string(), 0.7, 0.3));
    }
}
