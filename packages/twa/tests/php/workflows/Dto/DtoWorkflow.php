<?php

declare(strict_types=1);

namespace App\Dto;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\UpdateValidatorMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DtoWorkflow
{
    private ActivityProxy|Activities $activities;
    private int $total = 0;

    public function __construct()
    {
        $this->activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod('Dto')]
    public function run(Revision $revision)
    {
        $this->total = $revision->amount;
        yield $this->activities->validate($revision->account, 'ref', $revision->amount);
        if ($revision->note !== null && $revision->note->priority === Priority::High) {
            yield $this->activities->release($revision->note->text, 'ref', \count($revision->note->tags));
        }
        yield Workflow::await(fn() => $this->total > 100);

        return $this->total;
    }

    #[SignalMethod]
    public function add(Revision $revision): void
    {
        $this->total += $revision->amount;
    }

    #[SignalMethod]
    public function label(Labelled $labelled): void {}

    #[SignalMethod]
    public function mark(Marked $marked): void {}

    #[UpdateMethod]
    public function set(Revision $revision): int
    {
        $this->total = $revision->amount;

        return $this->total;
    }

    #[UpdateValidatorMethod(forUpdate: 'set')]
    public function validateSet(Revision $revision): void {}
}
