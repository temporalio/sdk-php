<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CallOnNullWorkflow
{
    private ?Weighing $held = null;
    private array $log = [];

    #[WorkflowMethod('CallOnNull')]
    public function run()
    {
        $i = 1;
        $local = null;
        try {
            $local->add($this->say(1));
        } catch (\Error $error) {
            $this->log[] = $error->getMessage();
        }
        try {
            $this->held->add($i++);
        } catch (\Error $error) {
            $this->log[] = $error->getMessage();
        }
        try {
            $this->find(false)->add($this->say(2));
        } catch (\Error $error) {
            $this->log[] = $error->getMessage();
        }
        try {
            yield from $this->other(false)->steps($this->say(4));
        } catch (\Error $error) {
            $this->log[] = $error->getMessage();
        }
        try {
            foreach ($this->other(false)->numbers($this->say(5)) as $number) {
                $this->log[] = $number;
            }
        } catch (\Error $error) {
            $this->log[] = $error->getMessage();
        }
        $this->log[] = yield from $this->other(true)->steps($this->say(6));
        foreach ($this->other(true)->numbers($this->say(7)) as $number) {
            $this->log[] = $number;
        }
        $local = new Weighing();
        $this->held = $local;

        return [$i, $local->add($i), $i++, $this->held->add($i++), $this->find(true)->add($this->say(3)), $i, $this->log];
    }

    private function other(bool $exists): ?Stepping
    {
        return $exists ? new Stepping() : null;
    }

    private function find(bool $exists): ?Weighing
    {
        return $exists ? $this->held : null;
    }

    private function say(int $value): int
    {
        $this->log[] = $value;

        return $value;
    }
}
