<?php

declare(strict_types=1);

namespace App\Options;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CalculatedOptionsWorkflow
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run(string $form)
    {
        switch ($form) {
            case 'pure':
                yield Workflow::executeActivity('pay', [], ActivityOptions::new()->withRetryOptions(RetryOptions::new()->withNonRetryableExceptions($this->classes())));
                break;
            case 'choice':
                yield Workflow::executeActivity('pay', [], ActivityOptions::new()->withTaskQueue(\is_string(config('queue')) ? 'fast' : 'slow'));
                break;
            case 'write':
                yield Workflow::executeActivity('pay', [], ActivityOptions::new()->withTaskQueue($this->counted()));
                break;
            case 'throw':
                yield Workflow::executeActivity('pay', [], ActivityOptions::new()->withTaskQueue($this->checked()));
                break;
            case 'endless':
                yield Workflow::executeActivity('pay', [], ActivityOptions::new()->withTaskQueue($this->endless()));
                break;
        }

        return $this->count;
    }

    private function classes(): array
    {
        $configured = config('classes');
        $classes = [];
        foreach (\is_array($configured) ? $configured : [] as $class) {
            if (\is_string($class)) {
                $classes[] = $class;
            }
        }

        return $classes;
    }

    private function counted(): string
    {
        if (\is_string(config('queue'))) {
            ++$this->count;
        }

        return 'queue';
    }

    private function checked(): string
    {
        if (\is_string(config('queue'))) {
            throw new \TypeError('queue');
        }

        return 'queue';
    }

    private function endless(): string
    {
        while (\is_string(config('queue'))) {
        }

        return 'queue';
    }
}
