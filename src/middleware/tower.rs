//! `tower::Layer` / `Service` (feature `tower-middleware`).
//!
//! Wraps any service whose request describes the model/scope/estimate and whose
//! response reports its [`Usage`]. Errors are boxed, as is conventional in tower.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use rust_decimal::Decimal;
use tower::{Layer, Service};

use super::CostGuard;
use crate::{ModelId, Tags, Usage};

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// Implement for your request type.
pub trait CostedRequest {
    fn model(&self) -> ModelId;
    fn scope(&self) -> String;
    fn estimated_cost(&self) -> Decimal;
    fn tags(&self) -> Tags {
        Tags::new()
    }
}

/// Implement for your response type.
pub trait CostedResponse {
    fn usage(&self) -> Usage;
}

#[derive(Clone)]
pub struct TokenomyLayer {
    guard: CostGuard,
}

impl TokenomyLayer {
    pub fn new(guard: CostGuard) -> Self {
        Self { guard }
    }
}

impl<S> Layer<S> for TokenomyLayer {
    type Service = TokenomyService<S>;
    fn layer(&self, inner: S) -> Self::Service {
        TokenomyService {
            inner,
            guard: self.guard.clone(),
        }
    }
}

#[derive(Clone)]
pub struct TokenomyService<S> {
    inner: S,
    guard: CostGuard,
}

impl<S, Req> Service<Req> for TokenomyService<S>
where
    S: Service<Req> + Clone + Send + 'static,
    S::Response: CostedResponse + Send + 'static,
    S::Error: Into<BoxError> + Send,
    S::Future: Send + 'static,
    Req: CostedRequest + Send + 'static,
{
    type Response = S::Response;
    type Error = BoxError;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx).map_err(Into::into)
    }

    fn call(&mut self, req: Req) -> Self::Future {
        // Take the service that was driven to readiness; leave a fresh clone behind.
        let clone = self.inner.clone();
        let mut inner = std::mem::replace(&mut self.inner, clone);
        let guard = self.guard.clone();
        Box::pin(async move {
            let (model, scope, est, tags) =
                (req.model(), req.scope(), req.estimated_cost(), req.tags());
            let (resp, _record) = guard
                .call(model, &scope, tags, est, move || async move {
                    let resp = inner
                        .call(req)
                        .await
                        .map_err(|e| Into::<BoxError>::into(e).to_string())?;
                    let usage = resp.usage();
                    Ok::<_, String>((resp, usage))
                })
                .await?;
            Ok(resp)
        })
    }
}
