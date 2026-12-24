<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

abstract class Priced
{
    abstract public int $price { get; }

    public int $total {
        get => $this->price * 2;
    }

    public string $label {
        get => 'priced';
    }
}

final class PricedBook extends Priced
{
    public int $price = 3;

    public string $label {
        get => "book {$this->total}";
    }
}

#[WorkflowInterface]
final class InheritedPropertyHooksWorkflow
{
    #[WorkflowMethod('InheritedPropertyHooks')]
    public function run()
    {
        yield Workflow::timer(1);
        $book = new PricedBook();

        return [$book->price, $book->total, $book->label];
    }
}
