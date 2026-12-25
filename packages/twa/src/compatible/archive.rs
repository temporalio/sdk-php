use super::compare_projects;
use crate::error::{Error, Result};
use crate::{ModelOptions, Project, children};
use serde_json::Value;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub(super) struct Archive(pub(super) PathBuf);

impl Drop for Archive {
    fn drop(&mut self) {
        children::remove(&self.0);
    }
}

impl Project {
    pub fn compatible_against(project: &Path, reference: &str, class: &str, world: ModelOptions, directory: &Path) -> Result<Value> {
        let repository = children::output(Command::new("git").arg("-C").arg(project).args(["rev-parse", "--show-toplevel", "--show-prefix"]))?;
        if !repository.status.success() {
            return Err(Error::Project(format!("The directory {} is not in a git repository.", project.display())));
        }
        let paths = String::from_utf8(repository.stdout).map_err(|err| Error::Project(err.to_string()))?;
        let (root, prefix) = paths.split_once('\n').ok_or_else(|| Error::Project("Cannot read the git repository path.".into()))?;
        let prefix = prefix.trim_end_matches(['\n', '/']);
        let missing = || Error::Project(format!("The class {class} does not exist at {reference}."));
        let resolve = |name: &str| children::output(Command::new("git").current_dir(root).args(["rev-parse", "--verify", "--end-of-options", name]));
        let tree = format!("{reference}^{{tree}}");
        let revision = resolve(&format!("{tree}:{prefix}"))?;
        if !revision.status.success() {
            if !prefix.is_empty() && resolve(&tree)?.status.success() {
                return Err(missing());
            }
            return Err(Error::Project(format!("The git ref {reference} does not exist.")));
        }
        let source = String::from_utf8_lossy(&revision.stdout);
        let snapshot = Archive(children::directory("against")?);
        let mut archive = children::spawn(
            Command::new("git").current_dir(root).args(["archive", "--format=tar", source.trim()]).stdout(Stdio::piped()).stderr(Stdio::null()),
        )?;
        let extracted = children::output(Command::new("tar").current_dir(&snapshot.0).args(["-xf", "-"]).stdin(archive.stdout.take().unwrap()));
        let archived = archive.wait()?;
        let extracted = extracted?;
        if !archived.success() || !extracted.status.success() {
            return Err(Error::Project(format!("Cannot extract the git ref {reference}.")));
        }
        if !snapshot.0.join("composer.json").is_file() {
            return Err(missing());
        }
        symlink(project.canonicalize()?.join("vendor"), snapshot.0.join("vendor"))?;
        let earlier = Project::open(&snapshot.0)?;
        let later = Project::open(project)?;
        let class = &later.resolve(class)?;
        if !earlier.exists(class)? {
            return Err(missing());
        }
        compare_projects((&earlier, class), (&later, class), world, directory)
    }
}
