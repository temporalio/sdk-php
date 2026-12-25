<?php

declare(strict_types=1);

namespace App\Unsupported;

use App\Dto\Revision;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ObjectInSideEffectWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $revision = Workflow::sideEffect(static fn(): Revision => new Revision('A', 1, null));
        $first = yield $revision;
        $first->account = 'changed';

        return yield $revision;
    }
}
