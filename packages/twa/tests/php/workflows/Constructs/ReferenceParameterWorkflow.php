<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReferenceParameterWorkflow
{
    #[WorkflowMethod('ReferenceParameter')]
    public function run(int $size)
    {
        $items = [];
        foreach ([1, 2] as $number) {
            $this->add($items, $number);
        }
        $added = $this->add($items, $size) + \count($items);
        $first = 1;
        $second = 2;
        $this->swap($first, $second);
        try {
            $this->fail($first);
        } catch (\LogicException) {
        }
        $this->create($created);
        yield from $this->wait($second);
        $kind = 'small';
        $this->rename($kind);
        $delay = $kind === 'large' ? 7 : 1;
        yield Workflow::timer($delay);

        return [$items, $added, $first, $second, $created, $kind];
    }

    private function add(array &$items, int $value): int
    {
        $this->append($items, $value);
        $value = \count($items);

        return $value;
    }

    private function append(array &$list, int $value): void
    {
        $list[] = $value;
    }

    private function swap(int &$left, int &$right): void
    {
        $kept = $left;
        $left = $right;
        $right = $kept;
    }

    private function fail(int &$value): void
    {
        $value = 9;
        throw new \LogicException('late');
    }

    private function create(?int &$value): void
    {
        $value = 4;
    }

    private function wait(int &$value): \Generator
    {
        $value++;
        yield Workflow::timer($value);
        $value++;
    }

    private function rename(string &$kind): void
    {
        $kind = 'large';
    }
}
