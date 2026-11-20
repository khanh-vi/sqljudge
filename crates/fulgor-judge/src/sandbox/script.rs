//! Trusted script rendering and collected query execution results.

use crate::sandbox::namespace::Namespace;
use fulgor_core::{DatasetSpec, Dialect, ProblemSpec, ReferenceOutput, VerificationOutput};
use serde::{Deserialize, Serialize};

/// A trusted DDL or seed script rendered against a dynamic schema namespace and dialect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedScript {
    raw: String,
}

impl TrustedScript {
    /// Wraps a raw script.
    #[must_use]
    pub fn new(raw: impl Into<String>) -> Self {
        Self { raw: raw.into() }
    }

    /// Renders the template placeholders `{namespace}`, `[namespace]`, and `<namespace>`
    /// into the concrete schema namespace for the target dialect.
    #[must_use]
    pub fn render(&self, ns: &Namespace, dialect: Dialect) -> String {
        let ns_str = ns.as_str();
        let rendered = self
            .raw
            .replace("{namespace}", ns_str)
            .replace("[namespace]", &format!("[{ns_str}]"))
            .replace("<namespace>", ns_str);

        match dialect {
            Dialect::Mssql => rendered,
            _ => rendered,
        }
    }

    /// Returns the raw unrendered template.
    #[must_use]
    pub fn raw(&self) -> &str {
        &self.raw
    }
}

/// Pair of DDL and seed scripts for initializing a dataset in a sandbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatasetScripts {
    pub ddl: TrustedScript,
    pub seed: TrustedScript,
}

impl DatasetScripts {
    /// Constructs a DatasetScripts pair from DDL and seed strings.
    #[must_use]
    pub fn new(ddl: impl Into<String>, seed: impl Into<String>) -> Self {
        Self {
            ddl: TrustedScript::new(ddl),
            seed: TrustedScript::new(seed),
        }
    }

    /// Extracts scripts from a problem DatasetSpec.
    #[must_use]
    pub fn from_dataset(dataset: &DatasetSpec) -> Self {
        Self {
            ddl: TrustedScript::new(&dataset.ddl_script),
            seed: TrustedScript::new(&dataset.seed_script),
        }
    }
}

/// Output captured by running a query in an isolated sandbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectedResult {
    pub columns: Vec<String>,
    pub row_count: usize,
    pub hashes: Vec<u64>,
    pub preview: Option<Vec<Vec<String>>>,
    pub execution_time_ms: u64,
}

impl CollectedResult {
    /// Converts this CollectedResult into a ReferenceOutput golden contract.
    #[must_use]
    pub fn into_reference_output(self) -> ReferenceOutput {
        ReferenceOutput {
            columns: self.columns,
            row_count: self.row_count,
            hashes: self.hashes,
            preview: self.preview,
            execution_time_ms: self.execution_time_ms,
        }
    }

    /// Verifies this CollectedResult against expected dataset hashes.
    #[must_use]
    pub fn into_verification_output(
        self,
        problem: &ProblemSpec,
        dataset: &DatasetSpec,
    ) -> VerificationOutput {
        crate::diff::verify_hashes(
            problem,
            dataset,
            self.columns,
            self.hashes,
            self.preview,
            self.execution_time_ms,
        )
    }
}

impl From<CollectedResult> for ReferenceOutput {
    fn from(c: CollectedResult) -> Self {
        c.into_reference_output()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn test_trusted_script_rendering() {
        let script = TrustedScript::new("CREATE TABLE [{namespace}].[Users] (id INT);");
        let ns = Namespace::new();
        let rendered = script.render(&ns, Dialect::Mssql);
        assert!(rendered.contains(ns.as_str()));
        assert!(!rendered.contains("{namespace}"));
    }
}
