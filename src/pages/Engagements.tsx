import { Link, useParams } from "react-router";
import { StatusBadge } from "@/components/badges";
import { EngagementView } from "@/components/engagement/EngagementView";
import { EmptyState, ErrorNotice, Loading, PageHeader } from "@/components/feedback";
import { Button } from "@/components/ui/button";
import { Card, CardTitle } from "@/components/ui/card";
import { formatDateTime } from "@/lib/labels";
import { isOpen, useEngagements } from "@/lib/queries";

export function EngagementPage() {
  const { id = "" } = useParams();
  return <EngagementView key={id} id={id} />;
}

/** The backend allows one open engagement, so this page shows it directly. */
export function Active() {
  const { data, error } = useEngagements();
  if (error) return <ErrorNotice error={error} />;
  if (!data) return <Loading />;
  const open = data.find((engagement) => isOpen(engagement.status));
  if (open) return <EngagementView key={open.id} id={open.id} />;
  return (
    <>
      <PageHeader title="Active" />
      <Card>
        <EmptyState
          title="Nothing is running"
          action={
            <Button asChild>
              <Link to="/new">New engagement</Link>
            </Button>
          }
        >
          A running engagement shows its progress, agents and log here.
        </EmptyState>
      </Card>
      {data.length > 0 && (
        <Card className="mt-5">
          <CardTitle>Past engagements</CardTitle>
          <ul className="mt-2 divide-y text-sm">
            {data.map((engagement) => (
              <li key={engagement.id}>
                <Link to={`/engagements/${engagement.id}`} className="-mx-3 flex items-center gap-4 rounded-sm px-3 py-3 transition-colors hover:bg-raised">
                  <span className="w-42">
                    <StatusBadge status={engagement.status} />
                  </span>
                  <span className="min-w-0 flex-1 truncate font-medium">{engagement.scope_name}</span>
                  <span className="text-muted-foreground">{formatDateTime(engagement.created_at)}</span>
                </Link>
              </li>
            ))}
          </ul>
        </Card>
      )}
    </>
  );
}
