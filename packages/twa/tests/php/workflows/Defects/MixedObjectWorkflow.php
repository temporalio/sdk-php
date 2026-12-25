<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MixedObjectWorkflow
{
    private MixedFolder $folder;

    public function __construct()
    {
        $this->folder = new MixedFolder();
        $this->folder->drafts[] = new Draft();
    }

    #[QueryMethod]
    public function drafts(): array
    {
        return $this->folder->drafts;
    }

    #[UpdateMethod]
    public function show(): array
    {
        return $this->folder->drafts;
    }

    #[WorkflowMethod]
    public function run(int $exit)
    {
        if ($exit === 1) {
            $counter = Workflow::newActivityStub(Counter::class, ActivityOptions::new()->withStartToCloseTimeout(5));
            yield $counter->record($this->folder->drafts);
        }
        if ($exit === 2) {
            yield Workflow::newUntypedChildWorkflowStub('Child', ChildWorkflowOptions::new())->execute([$this->folder->drafts]);
        }
        if ($exit === 3) {
            return Workflow::continueAsNew('MixedObjectWorkflow', [$this->folder->drafts]);
        }
        if ($exit === 4) {
            yield Workflow::await(fn () => false);
        }

        return $this->folder->drafts;
    }
}
