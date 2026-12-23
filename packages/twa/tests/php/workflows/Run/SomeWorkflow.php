<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Promise\Reasons;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SomeWorkflow
{
    #[WorkflowMethod]
    public function run(int $count): \Generator
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5);

        try {
            return yield Promise::some([
                'a' => Workflow::executeActivity('a', [], $options, 'int'),
                'b' => Workflow::executeActivity('b', [], $options, 'int'),
            ], $count);
        } catch (Reasons $e) {
            return count($e);
        } catch (\Throwable $e) {
            return $e->getMessage();
        }
    }
}
