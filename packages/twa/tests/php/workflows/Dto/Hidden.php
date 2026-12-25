<?php

declare(strict_types=1);

namespace App\Dto;

final class Hidden
{
    public string $shown = 'default';
    public int $count;
    private string $secret = 'private';
    protected string $inner = 'protected';
    private string $token;

    public function secret(): string
    {
        return $this->secret . '-' . $this->inner;
    }
}
