<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class HookedCart
{
    public array $prices = [];

    public int $total {
        get => count($this->prices) * 3;
    }

    public string $size {
        get {
            if ($this->total > 5) {
                return 'large';
            }

            return 'small';
        }
    }
}

#[WorkflowInterface]
final class PropertyHooksWorkflow
{
    private HookedCart $cart;

    private bool $isPaid {
        get => $this->paid >= $this->cart->total;
    }

    private int $paid = 0;

    public function __construct()
    {
        $this->cart = new HookedCart();
    }

    #[WorkflowMethod('PropertyHooks')]
    public function run()
    {
        $this->cart->prices[] = 2;
        $first = $this->cart->size;
        $this->cart->prices[] = 4;
        yield Workflow::await(fn(): bool => $this->isPaid);

        return [$first, $this->cart->size, "{$this->cart->total}", isset($this->cart->total), $this->paid];
    }

    #[SignalMethod]
    public function pay(int $amount): void
    {
        $this->paid += $amount;
    }
}
