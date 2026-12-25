<?php

declare(strict_types=1);

namespace App\Run;

use App\ChildWorkflow;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PlainYieldWorkflow
{
    private bool $ready = false;

    #[WorkflowMethod]
    public function run(string $mode): \Generator
    {
        if ($mode === 'handler') {
            yield Workflow::await(fn() => $this->ready);

            return 'C';
        }

        if ($mode === 'nested') {
            $outer = Workflow::async(function () {
                Workflow::asyncDetached(fn() => 1);
                yield 1;
                yield Workflow::timer(1);
                $this->ready = true;
            });
            $outer->cancel();
            yield Workflow::await(fn() => $this->ready);

            return 'D';
        }

        if ($mode === 'detached') {
            Workflow::asyncDetached(fn() => 1);
        } else {
            $scope = Workflow::async(static function () use ($mode) {
                if ($mode === 'failed') {
                    throw new \RuntimeException('failed');
                }
                yield Workflow::timer(5);
            });
        }

        $pending = $mode === 'timer' || $mode === 'timeout' || $mode === 'await';
        if (!$pending && $mode !== 'detached') {
            $scope->cancel();
        }
        if ($mode === 'bare') {
            yield;
        } else {
            yield 1;
        }

        try {
            if ($pending) {
                if ($mode === 'timer') {
                    $wait = Workflow::timer(1);
                } elseif ($mode === 'timeout') {
                    $wait = Workflow::awaitWithTimeout(1, fn() => false);
                } else {
                    $wait = Workflow::await(fn() => false);
                }
                $scope->cancel();
                yield $wait;
            } elseif ($mode === 'child') {
                $child = Workflow::newChildWorkflowStub(ChildWorkflow::class);
                yield $child->run('Ann');
            } else {
                yield Workflow::timer(1);
            }

            return 'D';
        } catch (CanceledFailure $e) {
            return 'C';
        }
    }

    #[SignalMethod]
    public function signal(): \Generator
    {
        yield from $this->handle();
    }

    #[UpdateMethod]
    public function update(): \Generator
    {
        yield from $this->handle();
    }

    private function handle(): \Generator
    {
        $scope = Workflow::async(static function () {
            yield Workflow::timer(5);
        });
        $scope->cancel();
        yield 1;
        try {
            yield Workflow::timer(1);
        } catch (CanceledFailure $e) {
            $this->ready = true;
        }
    }
}
