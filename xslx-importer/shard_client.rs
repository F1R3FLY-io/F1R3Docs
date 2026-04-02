use anyhow::{Context, Result};
use std::time::{SystemTime, UNIX_EPOCH};

/// Re-export generated protobuf types.
pub mod proto {
    tonic::include_proto!("casper.v1");
}

use proto::deploy_service_client::DeployServiceClient;
use proto::{
    DataAtNameQuery, DeployDataProto, Expr, Par, ProposeRequest,
};

/// High-level wrapper around the F1R3Node gRPC DeployService.
pub struct ShardClient {
    client: DeployServiceClient<tonic::transport::Channel>,
}

impl ShardClient {
    /// Connect to a F1R3Node shard at the given gRPC endpoint.
    pub async fn connect(endpoint: &str) -> Result<Self> {
        let client = DeployServiceClient::connect(endpoint.to_string())
            .await
            .with_context(|| format!("Failed to connect to F1R3Node at {}", endpoint))?;
        Ok(Self { client })
    }

    /// Deploy a rholang term to the shard.
    ///
    /// Returns the deploy ID on success.
    pub async fn deploy(&mut self, rholang_term: &str, deployer: &str) -> Result<String> {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)?
            .as_millis() as i64;

        let deploy_data = DeployDataProto {
            term: rholang_term.to_string(),
            timestamp,
            phlo_price: 1,
            phlo_limit: 500_000,
            valid_after_block_number: 0,
            deployer: deployer.to_string(),
            sig: String::new(),         // unsigned for local dev
            sig_algorithm: "secp256k1".to_string(),
        };

        let response = self
            .client
            .do_deploy(deploy_data)
            .await
            .context("DoDeploy RPC failed")?
            .into_inner();

        match response.message {
            Some(proto::deploy_response::Message::Result(r)) => Ok(r.deploy_id),
            Some(proto::deploy_response::Message::Error(e)) => {
                anyhow::bail!("Deploy error: {:?}", e.messages)
            }
            None => anyhow::bail!("Empty deploy response"),
        }
    }

    /// Propose a new block containing pending deploys.
    ///
    /// Returns the block hash on success.
    pub async fn propose(&mut self) -> Result<String> {
        let response = self
            .client
            .create_block(ProposeRequest {})
            .await
            .context("CreateBlock RPC failed")?
            .into_inner();

        match response.message {
            Some(proto::propose_response::Message::Result(r)) => Ok(r.block_hash),
            Some(proto::propose_response::Message::Error(e)) => {
                anyhow::bail!("Propose error: {:?}", e.messages)
            }
            None => anyhow::bail!("Empty propose response"),
        }
    }

    /// Run an exploratory deploy and listen for the result on the
    /// `@{"f1r3sheet:result"}` channel.
    ///
    /// This is a two-step operation:
    /// 1. Deploy the query term (which sends its result to `@{"f1r3sheet:result"}`)
    /// 2. Listen on that channel for the data
    pub async fn exploratory_deploy(&mut self, rholang_term: &str) -> Result<String> {
        // For exploratory deploys we use ListeningNameData on the result channel.
        // First deploy the query term.
        let _deploy_id = self.deploy(rholang_term, "").await?;
        let _block_hash = self.propose().await?;

        // Now listen on @{"f1r3sheet:result"}
        let name_par = Par {
            exprs: vec![Expr {
                expr_instance: Some(proto::expr::ExprInstance::GString(
                    "f1r3sheet:result".to_string(),
                )),
            }],
        };

        let query = DataAtNameQuery {
            name: Some(name_par),
            depth: 1,
        };

        let response = self
            .client
            .listening_name_data(query)
            .await
            .context("ListeningNameData RPC failed")?
            .into_inner();

        match response.message {
            Some(proto::listening_name_data_response::Message::Payload(payload)) => {
                // Collect all Par data from the response blocks
                let mut parts: Vec<String> = Vec::new();
                for block_info in &payload.block_info {
                    for par in &block_info.post_block_data {
                        for expr in &par.exprs {
                            match &expr.expr_instance {
                                Some(proto::expr::ExprInstance::GString(s)) => {
                                    parts.push(s.clone());
                                }
                                Some(proto::expr::ExprInstance::GInt(i)) => {
                                    parts.push(i.to_string());
                                }
                                None => {}
                            }
                        }
                    }
                }
                if parts.is_empty() {
                    Ok("(no data)".to_string())
                } else {
                    Ok(parts.join("\n"))
                }
            }
            Some(proto::listening_name_data_response::Message::Error(e)) => {
                anyhow::bail!("Listen error: {:?}", e.messages)
            }
            None => anyhow::bail!("Empty listen response"),
        }
    }
}
