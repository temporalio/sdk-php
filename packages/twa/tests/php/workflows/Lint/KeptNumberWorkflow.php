<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KeptNumberWorkflow
{
    private int $labels = 0;
    private int $shown = 0;
    private int $pages = 0;
    private int $lines = 0;
    private int $rounds = 0;
    private int $seen = 0;
    private int $wait = 1;
    private array $batch = [];
    private array $orders = [];

    #[WorkflowMethod('KeptNumber')]
    public function run(string $depot, int $labels = 0)
    {
        $this->labels = $labels;
        $this->pages = yield Workflow::executeActivity('lastPage', [$depot]);
        foreach (['a', 'b'] as $part) {
            $this->seen++;
            yield Workflow::executeActivity('open', [$this->seen, $part]);
        }
        while (true) {
            $this->labels++;
            $this->pages++;
            $this->shown++;
            $this->batch[] = yield Workflow::executeActivity('label', [$this->labels, $this->pages, $this->rounds]);
            yield from $this->save();
            $this->lines = 0;
            foreach ($this->batch as $line) {
                $this->lines++;
                yield Workflow::executeActivity('print', [$this->lines, $line]);
            }
            Workflow::getLogger()->info("Label {$this->shown}");
            $this->rounds++;
            $this->wait *= 2;
            yield Workflow::timer($this->wait);
            if ($this->orders !== []) {
                yield Workflow::executeActivity('order', [\array_shift($this->orders)]);
                continue;
            }
            if ($this->rounds > 100 || Workflow::getInfo()->shouldContinueAsNew) {
                break;
            }
        }
        $next = ['depot' => $depot];
        $next['labels'] = $this->labels;

        return yield Workflow::continueAsNew('KeptNumber', $next);
    }

    #[SignalMethod]
    public function order(string $order): void
    {
        $this->orders[] = $order;
    }

    private function save(): \Generator
    {
        yield Workflow::executeActivity('save', [$this->batch]);
        $this->batch = [];
    }
}
