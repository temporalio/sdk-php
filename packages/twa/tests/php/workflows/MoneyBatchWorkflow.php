<?php

declare(strict_types=1);

namespace App;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MoneyBatchWorkflow
{
    private $account;
    private array $references = [];
    private int $balance = 0;
    private int $count = 0;

    public function __construct()
    {
        $this->account = Workflow::newActivityStub(
            Activities::class,
            ActivityOptions::new()->withStartToCloseTimeout('5 seconds'),
        );
    }

    #[WorkflowMethod('MoneyBatch')]
    public function deposit(string $toAccountId, int $batchSize)
    {
        yield Workflow::await(fn() => $this->count === $batchSize);
        $referenceId = yield Workflow::sideEffect(static fn() => \random_int(1, 1000));
        yield $this->account->deposit($toAccountId, $referenceId, $this->balance);
    }

    #[SignalMethod]
    public function withdraw(string $fromAccountId, string $referenceId, int $amount)
    {
        if (isset($this->references[$referenceId])) {
            return;
        }

        yield $this->account->withdraw($fromAccountId, $referenceId, $amount);

        $this->references[$referenceId] = true;
        $this->balance += $amount;
        $this->count++;
    }
}
