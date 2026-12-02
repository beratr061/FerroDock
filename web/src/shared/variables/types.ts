import type { Schemas } from "@/shared/api/client";

export type Variable = Schemas["VariableDto"];
export type VariableInput = Schemas["VariableInputDto"];
export type VariableScope = Schemas["VariableScopeDto"];

export const SCOPES: VariableScope[] = ["runtime", "build", "all"];
