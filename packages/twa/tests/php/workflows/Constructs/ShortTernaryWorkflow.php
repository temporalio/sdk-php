<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ShortTernaryWorkflow
{
    private int $calls = 0;

    #[WorkflowMethod('ShortTernary')]
    public function run(?string $name, array $options)
    {
                yield Workflow::timer(1);
                $upper = trim($name ?? '') ?: 'empty';

                return [$name ?: 'nobody', $options['size'] ?? 0 ?: 4, $upper, strlen($name ?: 'abc'), $this->next() ?: 9, $this->next() ?: 9, $this->calls];
    }

    private function next(): int
    {
        return $this->calls++;
    }
}
