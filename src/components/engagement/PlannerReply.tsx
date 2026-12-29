import { useState } from "react";
import { ErrorNotice } from "@/components/feedback";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Confirm } from "@/components/ui/dialog";
import { Field, Textarea } from "@/components/ui/form";
import { api } from "@/lib/ipc";
import { useAction } from "@/lib/queries";

/** Answers the planner's question, or asks it to change the plan. */
export function PlannerReply({ id, question }: { id: string; question: string | null }) {
  const [message, setMessage] = useState("");
  const send = useAction(api.requestPlanChanges);
  const reject = useAction(api.rejectPlan);
  return (
    <Card>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          send.mutate([id, message]);
        }}
      >
        <Field
          id="planner-message"
          label={question === null ? "Want something changed?" : "Your answer"}
          hint={question === null ? "The planner writes a new revision, which you review again." : undefined}
        >
          <Textarea
            id="planner-message"
            className="min-h-20"
            value={message}
            onChange={(event) => setMessage(event.target.value)}
            placeholder={question === null ? "Leave out password guessing" : undefined}
          />
        </Field>
        <div className="mt-4 flex justify-between gap-2">
          <Button type="submit" variant="outline" disabled={message.trim() === "" || send.isPending}>
            {question === null ? "Request changes" : "Send answer"}
          </Button>
          <Confirm
            trigger={<Button variant="destructive">Reject plan</Button>}
            title="Reject this plan?"
            description="The engagement closes without testing anything. It stays in the audit log."
            action="Reject plan"
            onConfirm={() => reject.mutate([id])}
          />
        </div>
        <ErrorNotice error={send.error ?? reject.error} className="mt-3" />
      </form>
    </Card>
  );
}
