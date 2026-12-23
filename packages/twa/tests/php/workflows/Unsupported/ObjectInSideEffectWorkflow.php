<?php

declare(strict_types=1);

namespace App\Unsupported;

use App\Dto\Transfer;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ObjectInSideEffectWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $transfer = Workflow::sideEffect(static fn(): Transfer => new Transfer('A', 1, null));
        $first = yield $transfer;
        $first->account = 'changed';

        return yield $transfer;
    }
}
