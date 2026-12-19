/**
 * The built-in implementations. Importing a module registers its class under
 * the name a configuration selects it with, so a new language model, Nucleoid
 * runtime, reporter or stage algorithm joins by adding its module here.
 */
import "./llm/openrouter.ts";
import "./nucleoid/process.ts";
import "./reporting/terminal/milestones.ts";
import "./stages/augmentation/no-synthesizer.ts";
import "./stages/augmentation/transform-synthesizer.ts";
import "./stages/encoding/llm-implementer.ts";
import "./stages/encoding/llm-orienter.ts";
import "./stages/learning/llm-inducer.ts";
import "./stages/learning/llm-segmenter.ts";
import "./stages/prediction/connected-components.ts";
import "./stages/prediction/llm-renderer.ts";
import "./stages/prediction/llm-segmenter.ts";
import "./stages/prediction/whole-input.ts";
