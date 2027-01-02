import { ProjectDetailPage } from "@/features/projects";

import { ProjectServices } from "./ProjectServices";

export function ProjectWorkspace() {
  return <ProjectDetailPage renderServices={(project) => <ProjectServices key={project.id} project={project} />} />;
}
