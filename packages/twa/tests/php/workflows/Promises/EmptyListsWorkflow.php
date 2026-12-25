<?php

declare(strict_types=1);

namespace App\Promises;

use React\Promise\Exception\LengthException;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EmptyListsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $messages = [yield Promise::all([]), yield Promise::some([], 0)];
        try {
            yield Promise::any([]);
        } catch (LengthException $e) {
            $messages[] = $e->getMessage();
        }
        try {
            yield Promise::some([], 2);
        } catch (LengthException $e) {
            $messages[] = $e->getMessage();
        }
        $messages[] = yield Workflow::awaitWithTimeout(3, Promise::race([]));

        return $messages;
    }
}
