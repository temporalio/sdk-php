<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Common\SearchAttributes\SearchAttributeKey;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UpsertWorkflow
{
    #[WorkflowMethod]
    public function handle(int $count, string $payload): int
    {
        for ($i = 0; $i < $count; $i++) {
            Workflow::upsertMemo(["memo-$i" => $payload]);
            Workflow::upsertTypedSearchAttributes(SearchAttributeKey::forKeyword("Keyword$i")->valueSet($payload));
        }

        return $count;
    }
}
