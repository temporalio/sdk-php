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
    public function run(Transfer $transfer)
    {
        $this->total = $transfer->amount;
        yield $this->activities->withdraw($transfer->account, 'ref', $transfer->amount);
        if ($transfer->note !== null && $transfer->note->priority === Priority::High) {
            yield $this->activities->deposit($transfer->note->text, 'ref', \count($transfer->note->tags));
        }
        yield Workflow::await(fn() => $this->total > 100);

        return $this->total;
    }

    #[SignalMethod]
    public function add(Transfer $transfer): void
    {
        $this->total += $transfer->amount;
    }

    #[SignalMethod]
    public function label(Labelled $labelled): void {}

    #[SignalMethod]
    public function mark(Marked $marked): void {}

    #[UpdateMethod]
    public function set(Transfer $transfer): int
    {
        $this->total = $transfer->amount;

        return $this->total;
    }

    #[UpdateValidatorMethod(forUpdate: 'set')]
    public function validateSet(Transfer $transfer): void {}
}
