<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CancellationScopesWorkflow
{
    #[WorkflowMethod]
    public function handle(int $count): \Generator
    {
        $scopes = [];
        for ($i = 0; $i < $count; $i++) {
            $scopes[] = Workflow::async(static function () use ($i): \Generator {
                yield Workflow::timer(60);

                return $i;
            });
        }

        return yield Promise::all($scopes);
    }
}
