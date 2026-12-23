<?php

declare(strict_types=1);

namespace App\Defects;

use React\Promise\Deferred;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HandleIdentityWorkflow
{
    #[WorkflowMethod]
    public function run(int $exit)
    {
        $timer = Workflow::timer(1);
        $scope = Workflow::async(fn () => yield Workflow::timer(1));
        $deferred = new Deferred();
        $handles = [$timer, $scope, $deferred, $deferred->promise(), 0];
        $matches = [];
        foreach ($handles as $handle) {
            foreach ([1, 2, 3, 4, 5, 6, 7, 8] as $number) {
                if ($handle === $number) {
                    $matches[] = $number;
                }
            }
        }
        yield $timer;
        yield $scope;
        if ($exit === 1) {
            return [$timer];
        }
        if ($exit === 2) {
            yield Workflow::newActivityStub(Counter::class, ActivityOptions::new()->withStartToCloseTimeout(5))->record([$scope]);
        }

        return [$matches, $handles[2] === $handles[3], $handles[3] === $deferred->promise()];
    }
}
