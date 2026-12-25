<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow;
use Temporal\Workflow\Mutex;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DeskWorkflow
{
    private Mutex $mutex;
    private bool $isClosed = false;

    /** @var array<string, \stdClass> */
    private array $desks = [];

    /** @var array<string, string> */
    private array $answers = [];

    public function __construct()
    {
        $this->mutex = new Mutex();
    }

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->isClosed);

        return $this->answers;
    }

    #[UpdateMethod]
    public function book(string $name, string $person)
    {
        $desk = $this->desks[$name] ?? throw new ApplicationFailure('No desk', 'NoDesk', true);
        $this->checkFree($desk);

        yield Workflow::runLocked($this->mutex, function () use ($desk, $person) {
            $this->checkFree($desk);
            yield Workflow::timer(1);
            $desk->person = $person;
        });
    }

    #[UpdateMethod]
    public function answer(string $request)
    {
        if (isset($this->answers[$request])) {
            return $this->answers[$request];
        }

        yield $this->mutex->lock();
        try {
            if (isset($this->answers[$request])) {
                return $this->answers[$request];
            }
            yield Workflow::timer(1);

            return $this->answers[$request] = "{$request} is done";
        } finally {
            $this->mutex->unlock();
        }
    }

    #[SignalMethod]
    public function close(): void
    {
        $this->isClosed = true;
    }

    private function checkFree(\stdClass $desk): void
    {
        if ($desk->person !== null) {
            throw new ApplicationFailure('The desk is not free', 'NotFree', true);
        }
    }
}
