<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayLocal
{
    #[WorkflowMethod]
    public function run(\React\Promise\PromiseInterface $promise)
    {
        $replay = Workflow::isReplaying();
        if (!$replay) {
            yield $promise;
        }
    }
}
