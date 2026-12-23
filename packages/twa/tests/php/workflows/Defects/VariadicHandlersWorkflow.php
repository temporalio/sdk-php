<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow;
use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class VariadicHandlersWorkflow
{
    private array $signaled = [];
    private array $updated = [];

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn () => $this->signaled !== [] && $this->updated !== []);

        return [$this->signaled, $this->updated];
    }

    #[SignalMethod]
    public function add(int ...$values): void
    {
        $this->signaled = [is_array($values), count($values), $values, empty($values)];
    }

    #[UpdateMethod]
    public function put(...$values): int
    {
        $this->updated = [is_array($values), count($values)];

        return count($values);
    }

    #[QueryMethod]
    public function peek(int ...$values): array
    {
        return [is_array($values), count($values), $values, (bool) $values];
    }
}
