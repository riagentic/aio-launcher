// First run: one button installs the tools apps are built with (git, deno, am).
import type { JSX } from "aio";
import { toast } from "aio/ui";
import { launcher } from "../cell.ts";

const fail = (e: Error) => toast(e.message, { variant: "error" });
const LIST = new Intl.ListFormat("en", { type: "conjunction" });

export function Setup(): JSX.Element | null {
  const { missing, setup } = launcher;
  if (!missing.length && !setup.step && !setup.error) return null;
  const install = () =>
    launcher.installTools().then(
      () => launcher.missing.length ? undefined : launcher.check().catch(fail),
      fail,
    );
  return (
    <div class="error missing" role="alert">
      {setup.step ? <b>{setup.step}</b> : (
        <>
          {missing.length
            ? (
              <>
                <b>
                  To install apps, the launcher needs{" "}
                  {LIST.format(missing.map((m) => m.tool))}.
                </b>{" "}
                <button type="button" class="primary" onClick={install}>
                  Install
                </button>
              </>
            )
            : null}
          {setup.error ? <pre>{setup.error}</pre> : null}
          {setup.error && !missing.length
            ? (
              <button
                type="button"
                class="ghost"
                onClick={() => launcher.dismissSetup().catch(fail)}
              >
                Dismiss
              </button>
            )
            : null}
          {missing.length
            ? (
              <details>
                <summary>Or install by hand</summary>
                {missing.map((m) => (
                  <div key={m.tool}>
                    {m.tool}: <code>{m.how}</code>
                  </div>
                ))}
              </details>
            )
            : null}
        </>
      )}
    </div>
  );
}
