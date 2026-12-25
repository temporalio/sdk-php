<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MixedRaceWorkflow
{
    #[WorkflowMethod('MixedRace')]
    public function run()
    {
        $scope = Workflow::async(static function (): \Generator {
            yield Workflow::timer(2);

            return 'scope';
        });
        $step = Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'string');
        $first = yield Promise::race([$step, $scope]);
        $all = yield Promise::all([$scope, Workflow::timer(3)]);

        return [$first, $all];
    }
}
