<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReturnedGeneratorWorkflow
{
    private array $log = [];

    #[WorkflowMethod('ReturnedGenerator')]
    public function run(int $seconds): \Generator
    {
        return $this->work($seconds);
    }

    private function work(int $seconds): \Generator
    {
        $arrow = Workflow::async(fn() => $this->pause('arrow', $seconds));
        $function = Workflow::async(function () use ($seconds) {
            $this->log[] = 'function';

            return $this->pause('closure', $seconds++);
        });
        $detached = Workflow::asyncDetached(fn() => $this->pause('detached', 1));
        $result = [yield $arrow, yield $function, yield $detached, yield $this->plain()];
        try {
            yield Workflow::async(fn() => $this->fail());
        } catch (\Throwable $error) {
            $result[] = 'failed';
        }

        return [$result, $this->log, $seconds];
    }

    private function plain(): \Generator
    {
        return $this->pause('plain', 1);
    }

    private function pause(string $name, int $seconds): \Generator
    {
        $this->log[] = $name;
        yield Workflow::timer($seconds);

        return $name;
    }

    private function fail(): \Generator
    {
        yield Workflow::executeActivity('pay', [], ActivityOptions::new()->withStartToCloseTimeout(5));
    }
}
