<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ResolvedPromiseWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activity = Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');
        $scope = Workflow::async(static function () {
            yield Workflow::timer(1);

            return 4;
        });

        return [yield Promise::resolve($activity), yield Promise::resolve($scope), yield Promise::resolve(Promise::resolve(3))];
    }
}
