<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GetVersionWorkflow
{
    #[WorkflowMethod]
    public function handle(int $count): \Generator
    {
        $versions = [];
        for ($i = 0; $i < $count; $i++) {
            $versions[] = yield Workflow::getVersion("change-$i", Workflow::DEFAULT_VERSION, 1);
        }

        return $versions;
    }
}
