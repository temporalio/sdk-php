<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RepeatedMethodWorkflow
{
    private int $rounds = 0;

    #[WorkflowMethod('RepeatedMethod')]
    public function run()
    {
        $results = [];
        foreach ([1, 2] as $number) {
            $results[] = $this->kept($number);
            $results[] = $this->isKept($number);
            $results[] = $this->last($number === 1 ? [7] : []);
            $results[] = $this->failure($number);
            $results[] = (new RepeatedMethodItem($number))->kept;
            $results[] = $number === 1 ? $this->withDefault(8) : $this->withDefault();
        }
        while ($this->hasNext()) {
            $results[] = $this->rounds;
        }
        yield Workflow::timer(1);

        return $results;
    }

    private function kept(int $number): ?int
    {
        if ($number === 1) {
            $kept = 5;
        }

        return $kept ?? null;
    }

    private function isKept(int $number): bool
    {
        if ($number === 1) {
            $kept = 5;
        }

        return isset($kept);
    }

    private function last(array $items): ?int
    {
        foreach ($items as $item) {
        }

        return $item ?? null;
    }

    private function failure(int $number): ?string
    {
        try {
            if ($number === 1) {
                throw new \LogicException('first');
            }
        } catch (\LogicException $error) {
        }

        return isset($error) ? 'failed' : null;
    }

    private function withDefault(int $value = 3): int
    {
        return $value;
    }

    private function hasNext(): bool
    {
        if ($this->rounds === 0) {
            $isFirst = true;
        }
        $this->rounds++;

        return $isFirst ?? false;
    }
}

final class RepeatedMethodItem
{
    public ?int $kept;

    public function __construct(int $number)
    {
        if ($number === 1) {
            $kept = 5;
        }
        $this->kept = $kept ?? null;
    }
}
