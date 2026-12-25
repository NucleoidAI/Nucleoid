/**
 * The built-in implementations. Importing a module registers its class under
 * the name a configuration selects it with, so a new conductor, Nucleoid
 * runtime or reporter joins by adding its module here.
 */
import "./conductor/attach.ts";
import "./conductor/opencode.ts";
import "./conductor/pi.ts";
import "./conductor/qwen-code.ts";
import "./nucleoid/process.ts";
import "./reporting/terminal/milestones.ts";
