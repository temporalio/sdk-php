<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ListedGeneratorWorkflow
{
    #[WorkflowMethod('ListedGenerator')]
    public function run()
    {
        $i = 1;
        $result = [];
        foreach ($this->weights(['b' => 2, 'a' => 1, 'none' => 0], $i++) as $name => $weight) {
            yield Workflow::timer($this->id($weight));
            $result[] = "$name $weight $i";
        }
        foreach ($this->numbers(3) as $index => $number) {
            if ($number === 7) {
                break;
            }
            $result[] = [$index, $number];
        }
        foreach ($this->numbers(-1) as $number) {
            $result[] = $number;
        }
        foreach ($this->repeated() as $key => $value) {
            $result[] = [$key, $value];
        }

        return $result;
    }

    private function weights(array $weights, int $factor): \Generator
    {
        foreach ($weights as $name => $weight) {
            if ($weight === 0) {
                return;
            }
            $weight *= $factor;
            yield $name => $weight + $factor;
        }
        yield 'last' => 100;
    }

    private function numbers(int $first): iterable
    {
        yield $first++;
        if ($first < 1) {
            return 'done';
        }
        yield $first;
        yield 7;
        yield 8;
    }

    private function repeated(): \Generator
    {
        yield 'same' => 1;
        yield 'same' => 2;
        yield '5' => null;
    }

    private function id(int $value): int
    {
        return $value;
    }
}
