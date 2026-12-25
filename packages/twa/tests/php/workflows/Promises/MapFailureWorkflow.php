<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MapFailureWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Promise::map([Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'), Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')], static function (int $value): int {
                if ($value === 1) {
                    throw new \LogicException('one');
                }

                return $value;
            });
        } catch (\LogicException $e) {
            return $e->getMessage();
        }
    }
}
